// `Card` — the card shell (the one justified molecule seed; the bead mini-terminal
// composite is 3b). A panel-elevation `Surface` with the panel radius + padding.
// No shadow/glow — it separates from its container by elevation + a hairline seam.

import type { ReactNode } from "react";

import { cn } from "../cn";
import { Surface, type SurfaceProps } from "./Surface";

export type CardProps = {
  elevation?: SurfaceProps["elevation"];
  seam?: SurfaceProps["seam"];
  className?: string;
  children?: ReactNode;
};

export function Card({ elevation = "panel", seam = "hairline", className, children }: CardProps) {
  return (
    <Surface elevation={elevation} seam={seam} className={cn("rounded-panel p-3", className)}>
      {children}
    </Surface>
  );
}
