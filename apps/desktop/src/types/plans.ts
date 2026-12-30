export type ResolutionIssue =
  | {
      kind: "missingDependency";
      source: string;
      dependency: string;
      requirement: string;
    }

  | {
      kind: "disabledDependency";
      source: string;
      dependency: string;
    }
  | {
      kind: "incompatibleDependencyVersion";
      source: string;
      dependency: string;
      actual: string;
      requirement: string;
    }
  | {
      kind: "declaredConflict";
      first: string;
      second: string;
    }
  | {
      kind: "dependencyCycle";
      mods: string[];
    };

export interface ResolutionReport {
  profile: string;
  ordered: {
    package: { mod_id: string; version: string };
    variantId: string;
    priority: number;
  }[];
  issues: ResolutionIssue[];
}

export interface PlanTargetPreview {
  kind: "path" | "opaque";
  value: string;
}

export interface PatchOperationPreview {
  order: number;
  sourceMod: string;
  action: "replace" | "add" | "remove" | "copy_original" | "list_patch" | "transform";
  target: PlanTargetPreview;
  contentPath: string | null;
  size: number | null;
}

export interface PatchConflictPreview {
  target: PlanTargetPreview;
  mods: string[];
}

/** A mod that loses some of its changes because another one wins. */
export interface ModClash {
  modId: string;
  winnerId: string;
  files: number;
  /** All the files that the mod changes. */
  total: number;
}

export interface PatchPlanPreview {
  previewId: string;
  pageSize: number;
  operationOffset: number;
  conflictOffset: number;
  operationCount: number;
  requiredStagingBytes: number;
  verifiedPackages: number;
  conflictCount: number;
  installationBound: boolean;
  operations: PatchOperationPreview[];
  conflicts: PatchConflictPreview[];
}
