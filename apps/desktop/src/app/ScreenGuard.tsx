import { CircleAlert, RefreshCw } from "lucide-react";
import { Component, type ReactNode } from "react";
import { t } from "../i18n";

interface Props {
  /** The open page. Going to another one is enough to leave the one that failed. */
  page?: string;
  children: ReactNode;
}

/** If a page cannot be shown, says it in its place. Without this, the whole window would be empty. */
export class ScreenGuard extends Component<Props, { failed: boolean }> {
  override state = { failed: false };
  /** The page that the player left can fail while it closes, and the new one is fine. */
  private canShowAgain = false;

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override componentDidUpdate(before: Props) {
    if (before.page === this.props.page) return;
    this.canShowAgain = true;
    if (this.state.failed) this.setState({ failed: false });
  }

  override componentDidCatch() {
    if (!this.canShowAgain) return;
    this.canShowAgain = false;
    this.setState({ failed: false });
  }

  override render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="empty-state" role="alert">
        <CircleAlert size={28} />
        <strong>{t("No se ha podido mostrar esta pantalla.")}</strong>
        <button type="button" className="secondary-button" onClick={() => this.setState({ failed: false })}>
          <RefreshCw size={16} />
          {t("Reintentar")}
        </button>
      </div>
    );
  }
}
