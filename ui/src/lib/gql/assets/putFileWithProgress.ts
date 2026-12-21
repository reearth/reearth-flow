export type UploadProgress = {
  loaded: number;
  total: number;
  /** 0-100. Undefined while the total transfer size is not yet known. */
  percent?: number;
};

export type UploadResult = {
  status: number;
  statusText: string;
  responseText: string;
};

type SendArgs = {
  method: "PUT" | "POST";
  url: string;
  body: XMLHttpRequestBodyInit;
  /** Used for progress when the browser cannot compute the request's length. */
  size: number;
  headers?: Record<string, string | undefined | null>;
  stallTimeoutMs?: number;
  onProgress?: (progress: UploadProgress) => void;
  /** Aborting before the body is fully sent rejects with an AbortError. */
  signal?: AbortSignal;
};

type PutFileArgs = Omit<SendArgs, "method" | "body" | "size"> & {
  file: File;
};

/**
 * Sends a request body, reporting upload progress as it goes.
 *
 * Uses XMLHttpRequest rather than fetch because fetch cannot report progress on
 * a request body — it only resolves once the whole response is available, which
 * leaves a multi-megabyte upload indistinguishable from a hung one.
 */
export function sendWithProgress({
  method,
  url,
  body,
  size,
  headers,
  stallTimeoutMs,
  onProgress,
  signal,
}: SendArgs): Promise<UploadResult> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) {
      reject(new DOMException("the upload was cancelled", "AbortError"));
      return;
    }

    const xhr = new XMLHttpRequest();
    // Guards against settling twice, since aborting on stall also fires onabort.
    let settled = false;
    let stallTimer: ReturnType<typeof setTimeout> | undefined;

    const clearStallTimer = () => {
      if (stallTimer) clearTimeout(stallTimer);
      stallTimer = undefined;
    };

    const onSignalAbort = () => {
      fail(new DOMException("the upload was cancelled", "AbortError"));
      xhr.abort();
    };

    const settle = () => {
      settled = true;
      clearStallTimer();
      signal?.removeEventListener("abort", onSignalAbort);
    };

    const fail = (error: string | Error) => {
      if (settled) return;
      settle();
      reject(typeof error === "string" ? new Error(error) : error);
    };

    const succeed = () => {
      if (settled) return;
      settle();
      resolve({
        status: xhr.status,
        statusText: xhr.statusText,
        responseText: xhr.responseText,
      });
    };

    const armStallTimer = () => {
      if (!stallTimeoutMs) return;
      clearStallTimer();
      stallTimer = setTimeout(() => {
        const minutes = Math.round(stallTimeoutMs / 60_000);
        // Reject before aborting: abort() synchronously fires onabort, which
        // would otherwise settle the promise with the generic abort message and
        // lose the real reason.
        fail(
          `transfer stalled — no bytes sent for ${minutes} minute${minutes === 1 ? "" : "s"}`,
        );
        xhr.abort();
      }, stallTimeoutMs);
    };

    xhr.open(method, url, true);

    Object.entries(headers ?? {}).forEach(([name, value]) => {
      // Skip empty values: an empty string is still sent as a real header.
      if (value) xhr.setRequestHeader(name, value);
    });

    xhr.upload.onprogress = (event) => {
      armStallTimer();
      const total = event.lengthComputable ? event.total : size;
      onProgress?.({
        loaded: event.loaded,
        total,
        percent: total
          ? Math.min(100, Math.round((event.loaded / total) * 100))
          : undefined,
      });
    };

    // The body is sent; anything after this is the server's turn, so a stall
    // here is a slow response rather than a stuck upload. The server acts on a
    // delivered body whether or not we wait, so the signal no longer aborts.
    xhr.upload.onload = () => {
      clearStallTimer();
      signal?.removeEventListener("abort", onSignalAbort);
    };

    xhr.onload = () => succeed();
    xhr.onerror = () =>
      fail(
        "the request never reached the server (connectivity, CORS, or a blocked request)",
      );
    xhr.ontimeout = () => fail("the request timed out");
    xhr.onabort = () => fail("the upload was aborted");

    signal?.addEventListener("abort", onSignalAbort);
    armStallTimer();
    xhr.send(body);
  });
}

/** PUTs a file to a URL, such as a signed storage URL, reporting progress. */
export const putFileWithProgress = ({ file, ...args }: PutFileArgs) =>
  sendWithProgress({ ...args, method: "PUT", body: file, size: file.size });
