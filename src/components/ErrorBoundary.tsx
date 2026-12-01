// Filet de sécurité : si un écran plante, on l'indique sans perdre l'application.
import { Component, type ReactNode } from "react";

export class ErrorBoundary extends Component<{ children: ReactNode; resetKey?: string }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) { return { error }; }
  componentDidUpdate(prev: { resetKey?: string }) {
    if (prev.resetKey !== this.props.resetKey && this.state.error) this.setState({ error: null });
  }
  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="page page-narrow">
        <div className="empty" style={{ alignItems: "flex-start", textAlign: "left" }}>
          <h3>Cet écran a rencontré un problème</h3>
          <p>Vos données ne sont pas touchées. Vous pouvez revenir en arrière ou relancer l’affichage.</p>
          <pre style={{ whiteSpace: "pre-wrap", fontSize: 12, color: "var(--muted)", maxHeight: 200, overflow: "auto", margin: 0 }}>{`${this.state.error?.message ?? this.state.error}\n\n${this.state.error?.stack ?? ""}`}</pre>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn" onClick={() => history.back()}>Revenir</button>
            <button className="btn btn-primary" onClick={() => location.reload()}>Relancer l’affichage</button>
          </div>
        </div>
      </div>
    );
  }
}
