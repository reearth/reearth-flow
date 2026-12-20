export type FeatureRowsStatus = {
  url: string;
  rowCount: number;
  totalRows: number;
  viewCount: number;
  searchTerm: string;
  searching: boolean;
  done: boolean;
  truncated: boolean;
  skippedLines: number;
  columns: readonly string[];
  geometryType: string | null;
  error: string | null;
  session: number;
};

export type FeatureRowRecord = {
  row: number;
  id: unknown;
  attributes: Record<string, unknown>;
};

export type WorkerRequest =
  | { type: "open"; url: string }
  | { type: "search"; url: string; term: string }
  | { type: "rows"; id: number; url: string; start: number; count: number }
  | { type: "line"; id: number; url: string; row: number }
  | { type: "viewIndex"; id: number; url: string; row: number }
  // The first loaded row whose key matches: the feature id when `key` is
  // null, else that attribute. Values are compared as `matchKeyOf` gives them.
  | {
      type: "find";
      id: number;
      url: string;
      key: string | null;
      value: string;
    };

export type StatusMessage = Omit<FeatureRowsStatus, "columns" | "session"> & {
  columns?: readonly string[];
};

export type WorkerResponse =
  | { type: "status"; status: StatusMessage }
  | { type: "rows"; id: number; searchTerm: string; rows: FeatureRowRecord[] }
  | { type: "line"; id: number; text: string | null }
  | { type: "viewIndex"; id: number; index: number }
  | { type: "find"; id: number; row: number };
