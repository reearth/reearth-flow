import type { RequestMiddleware } from "graphql-request";
import { isArray, set } from "lodash-es";

const isExtractableFile = <ValueType>(value: ValueType) => {
  return (
    (typeof File !== "undefined" && value instanceof File) ||
    (typeof Blob !== "undefined" && value instanceof Blob) ||
    (typeof Buffer !== "undefined" && value instanceof Buffer) ||
    (typeof value === `object` &&
      value !== null &&
      `pipe` in value &&
      typeof value.pipe === `function`)
  );
};

//@ts-expect-error ignoring errors from "is object"
const isPlainObject = <T>(value: T): value is object =>
  //@ts-expect-error ignoring errors that constructor is not defined
  value && [undefined, Object].includes(value.constructor);

const recursiveExtractFiles = (
  variableKey: string,
  variableValue: any,
  prefix: string,
): any => {
  if (isExtractableFile(variableValue)) {
    return [
      {
        variableKey: [`${prefix}.${variableKey}`],
        file: variableValue,
      },
    ];
  }

  if (
    isArray(variableValue) &&
    variableValue.every((item) => isExtractableFile(item))
  ) {
    return variableValue.map((file, fileIndex) => {
      return {
        variableKey: [`${prefix}.${variableKey}.${fileIndex}`],
        file,
      };
    });
  }

  if (isPlainObject(variableValue)) {
    const ggg = Object.entries(variableValue)
      .map(([key, value]: any) =>
        recursiveExtractFiles(key, value, `${prefix}.${variableKey}`),
      )
      .flat();

    return ggg;
  }

  return [];
};

/**
 * Builds a GraphQL multipart request (the graphql-multipart-request spec) from a
 * JSON request body, or returns undefined when `variables.input` holds no file.
 */
export const toMultipartBody = (
  body: string,
  variables: unknown,
): FormData | undefined => {
  const files = Object.entries(
    (variables as { input: unknown } | undefined)?.["input"] || {},
  ).flatMap(([variableKey, variableValue]) => {
    return recursiveExtractFiles(variableKey, variableValue, "variables.input");
  });

  if (!files.length) return undefined;

  const form = new FormData();
  const parsedBody = JSON.parse(body);
  for (const file of files) {
    //remove file here to reduce request size
    set(parsedBody, file.variableKey[0], null);
  }
  form.append("operations", JSON.stringify(parsedBody));

  const map = files.reduce((accumulator, { variableKey }, index) => {
    return {
      ...accumulator,
      [index.toString()]: variableKey,
    };
  }, {});

  form.append("map", JSON.stringify(map));

  for (let index = 0; index < files.length; index++) {
    const file = files[index];
    form.append(index.toString(), file.file);
  }

  return form;
};

// The server treats an expired token as anonymous, so a token fixed at client
// creation turns private projects into "not found" once it expires.
export const requestMiddleware =
  (getAuthHeaders: () => Promise<Record<string, string>>): RequestMiddleware =>
  async (request) => {
    const headers = new Headers(request.headers);
    for (const [key, value] of Object.entries(await getAuthHeaders())) {
      headers.set(key, value);
    }

    const form = toMultipartBody(request.body as string, request.variables);
    if (!form) {
      return { ...request, headers };
    }

    headers.delete("Content-Type");

    return { ...request, body: form, headers };
  };
