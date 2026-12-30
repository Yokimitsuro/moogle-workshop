import { t } from "../../../i18n";
import type { ResolutionIssue } from "../../../types";

export function describeIssue(issue: ResolutionIssue): string {
  switch (issue.kind) {
    case "missingDependency":
      return t("{source} necesita {dependency} {requirement}", { source: issue.source, dependency: issue.dependency, requirement: issue.requirement });
    case "disabledDependency":
      return t("{source} necesita que actives {dependency}", { source: issue.source, dependency: issue.dependency });
    case "incompatibleDependencyVersion":
      return t("{dependency} {actual} no cumple {requirement} para {source}", { dependency: issue.dependency, actual: issue.actual, requirement: issue.requirement, source: issue.source });
    case "declaredConflict":
      return t("{first} entra en conflicto con {second}", { first: issue.first, second: issue.second });
    case "dependencyCycle":
      return t("Ciclo de dependencias: {mods}", { mods: issue.mods.join(" → ") });
  }
}
