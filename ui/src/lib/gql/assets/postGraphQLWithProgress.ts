import type { DocumentNode } from "graphql";
import { print } from "graphql";
import { ClientError } from "graphql-request";
import type { GraphQLResponse } from "graphql-request";

import type { GraphQLTransport } from "../provider";
import { toMultipartBody } from "../provider/GraphQLRequestMiddleware";

import { sendWithProgress } from "./putFileWithProgress";
import type { UploadProgress } from "./putFileWithProgress";

type Args = {
  transport: GraphQLTransport;
  document: DocumentNode;
  variables: { input: Record<string, unknown> };
  /** The size of the file in the request, for progress when it is not computable. */
  size: number;
  onProgress?: (progress: UploadProgress) => void;
  signal?: AbortSignal;
};

/**
 * Sends a GraphQL operation whose `input` carries a file as a multipart request,
 * reporting upload progress, and resolves with its `data`.
 *
 * It rejects with a `ClientError` when the API answers with GraphQL errors or a
 * non-2xx status, the same as the SDK, so callers read plan limits from it alike.
 */
export async function postGraphQLWithProgress<TData>({
  transport,
  document,
  variables,
  size,
  onProgress,
  signal,
}: Args): Promise<TData> {
  const query = print(document);
  const body = toMultipartBody(JSON.stringify({ query, variables }), variables);
  if (!body) throw new Error("the request has no file to upload");

  const result = await sendWithProgress({
    method: "POST",
    url: transport.endpoint,
    body,
    size,
    headers: await transport.getAuthHeaders(),
    onProgress,
    signal,
  });

  let json: Partial<GraphQLResponse<TData>> | undefined;
  try {
    json = JSON.parse(result.responseText);
  } catch {
    json = undefined;
  }

  const ok = result.status >= 200 && result.status < 300;
  if (!ok || !json || json.errors?.length || !json.data) {
    throw new ClientError(
      {
        data: json?.data,
        errors: json?.errors,
        extensions: json?.extensions,
        status: result.status,
        headers: new Headers(),
        body: result.responseText,
      },
      { query, variables },
    );
  }

  return json.data;
}
