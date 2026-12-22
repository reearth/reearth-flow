import { parse } from "graphql";
import { ClientError } from "graphql-request";
import { afterEach, describe, expect, test, vi } from "vitest";

import { toPlanLimit } from "../policy/errors";

import { postGraphQLWithProgress } from "./postGraphQLWithProgress";

let notifySent: (xhr: FakeXHR) => void = () => {};

class FakeXHR {
  static last: FakeXHR;

  status = 0;
  statusText = "";
  responseText = "";
  method?: string;
  url?: string;
  sentBody?: unknown;
  headers: Record<string, string> = {};

  upload: {
    onprogress?: (e: {
      loaded: number;
      total: number;
      lengthComputable: boolean;
    }) => void;
    onload?: () => void;
  } = {};

  onload?: () => void;
  onerror?: () => void;
  ontimeout?: () => void;
  onabort?: () => void;

  constructor() {
    FakeXHR.last = this;
  }

  open(method: string, url: string) {
    this.method = method;
    this.url = url;
  }

  setRequestHeader(name: string, value: string) {
    this.headers[name] = value;
  }

  send(body: unknown) {
    this.sentBody = body;
    notifySent(this);
  }

  abort() {
    this.onabort?.();
  }

  respond(status: number, body: unknown) {
    this.status = status;
    this.responseText =
      typeof body === "string" ? body : JSON.stringify(body ?? null);
    this.upload.onload?.();
    this.onload?.();
  }
}

const mutation = parse(`
  mutation CreateAsset($input: CreateAssetInput!) {
    createAsset(input: $input) {
      asset {
        id
      }
    }
  }
`);

const transport = {
  endpoint: "https://api.example.com/api/graphql",
  getAuthHeaders: async () => ({ authorization: "Bearer t" }),
};

// The request is sent only once the auth headers resolve.
const nextSend = () =>
  new Promise<FakeXHR>((resolve) => {
    notifySent = resolve;
  });

const file = new File(["abc"], "points.geojson");

const post = (onProgress?: () => void) =>
  postGraphQLWithProgress<{ createAsset: { asset: { id: string } } }>({
    transport,
    document: mutation,
    variables: { input: { workspaceId: "ws-1", file } },
    size: file.size,
    onProgress,
  });

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("postGraphQLWithProgress", () => {
  test("POSTs a multipart request with the auth header and resolves with data", async () => {
    vi.stubGlobal("XMLHttpRequest", FakeXHR);
    const sending = nextSend();
    const promise = post();
    const xhr = await sending;

    expect(xhr.method).toBe("POST");
    expect(xhr.url).toBe(transport.endpoint);
    expect(xhr.headers).toEqual({ authorization: "Bearer t" });
    const form = xhr.sentBody as FormData;
    expect(JSON.parse(form.get("operations") as string)).toMatchObject({
      variables: { input: { workspaceId: "ws-1", file: null } },
    });
    expect(JSON.parse(form.get("map") as string)).toEqual({
      0: ["variables.input.file"],
    });
    expect((form.get("0") as File).name).toBe("points.geojson");

    xhr.respond(200, { data: { createAsset: { asset: { id: "a1" } } } });

    await expect(promise).resolves.toEqual({
      createAsset: { asset: { id: "a1" } },
    });
  });

  test("reports upload progress", async () => {
    vi.stubGlobal("XMLHttpRequest", FakeXHR);
    const onProgress = vi.fn();
    const sending = nextSend();
    const promise = post(onProgress);
    const xhr = await sending;

    xhr.upload.onprogress?.({ loaded: 1, total: 4, lengthComputable: true });
    expect(onProgress).toHaveBeenCalledWith({
      loaded: 1,
      total: 4,
      percent: 25,
    });

    xhr.respond(200, { data: { createAsset: { asset: { id: "a1" } } } });
    await promise;
  });

  test("rejects with a ClientError that carries the plan limit", async () => {
    vi.stubGlobal("XMLHttpRequest", FakeXHR);
    const sending = nextSend();
    const promise = post();
    const xhr = await sending;

    xhr.respond(200, {
      data: { createAsset: null },
      errors: [
        {
          message:
            "this asset is larger than the workspace's plan allows: the limit is 5MB",
        },
      ],
    });

    const err = await promise.catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ClientError);
    expect(toPlanLimit(err)).toEqual({ kind: "assetTooLarge", limit: "5MB" });
  });

  test("rejects with a ClientError for a non-JSON error response", async () => {
    vi.stubGlobal("XMLHttpRequest", FakeXHR);
    const sending = nextSend();
    const promise = post();
    const xhr = await sending;

    xhr.respond(502, "<html>Bad Gateway</html>");

    const err = await promise.catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ClientError);
    expect((err as ClientError).response.status).toBe(502);
  });
});
