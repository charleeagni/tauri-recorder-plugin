import { useState, useEffect } from 'react';
import type { RuntimeState, Readiness, OverlayPhaseViews, OverlayMode } from './index';
import { subscribeOverlayState, resolveOverlayView } from './index';

export interface UseOverlayStateOptions {
  overlayMode?: OverlayMode;
  includeInitialState?: boolean;
}

export interface UseOverlayStateResult {
  state: RuntimeState | null;
  readiness: Readiness | null;
}

/**
 * Subscribe to recorder overlay state. On mount, sets the overlay mode,
 * fetches initial runtime state, and subscribes to the STATE channel.
 * On unmount, removes the subscription.
 */
export function useOverlayState(options?: UseOverlayStateOptions): UseOverlayStateResult {
  const [state, setState] = useState<RuntimeState | null>(null);
  const [readiness, setReadiness] = useState<Readiness | null>(null);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    subscribeOverlayState((s, r) => {
      if (!cancelled) {
        setState(s);
        setReadiness(r);
      }
    }, options).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  // options is intentionally excluded: subscribeOverlayState is called once on mount.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return { state, readiness };
}

/**
 * Resolve the active overlay view for the current recorder phase.
 * Returns the component/value from `views` that matches the current phase,
 * or `fallback` (or null) if no match exists.
 *
 * The `state` prop passed to the resolved view includes the full RuntimeState
 * so consumer UI can access all state fields.
 */
export function useOverlayView<T>(
  views: OverlayPhaseViews<T>,
  options?: UseOverlayStateOptions
): T | null {
  const { state } = useOverlayState(options);
  return resolveOverlayView(state, views);
}

/**
 * A default overlay indicator component that shows a simple pill with the current state.
 */
export function DefaultOverlayIndicator() {
  const view = useOverlayView({
    recording: "🔴 Recording...",
    transcribing: "⏳ Transcribing...",
    error: "❌ Error",
    fallback: "Initializing...",
  });

  if (!view) return null;

  return (
    <div style={{
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      height: '100vh',
      width: '100vw',
      pointerEvents: 'none'
    }}>
      <div style={{
        background: 'rgba(0, 0, 0, 0.75)',
        color: 'white',
        padding: '8px 16px',
        borderRadius: '20px',
        fontSize: '14px',
        fontWeight: 500,
        fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif',
        backdropFilter: 'blur(10px)',
        border: '1px solid rgba(255, 255, 255, 0.1)',
        boxShadow: '0 4px 12px rgba(0, 0, 0, 0.2)'
      }}>
        {view}
      </div>
    </div>
  );
}

export interface RecorderOverlayProps {
  views?: OverlayPhaseViews<React.ReactNode>;
  options?: UseOverlayStateOptions;
}

/**
 * A convenience component for the overlay window.
 * By default, it renders DefaultOverlayIndicator.
 */
export function RecorderOverlay({ views, options }: RecorderOverlayProps) {
  const { state } = useOverlayState(options);
  
  if (views) {
    const View = resolveOverlayView(state, views);
    return <>{View}</>;
  }

  return <DefaultOverlayIndicator />;
}
