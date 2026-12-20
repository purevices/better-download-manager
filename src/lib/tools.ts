import { useEffect, useState } from "react";
import { getApi } from "./api";
import type { ToolStatus } from "./types";

export function useTools(open: boolean) {
  const [tools, setTools] = useState<ToolStatus | null>(null);
  useEffect(() => {
    if (!open) return;
    let active = true;
    const refresh = () => {
      getApi().then((api) => api.getToolStatus()).then((status) => {
        if (active) setTools(status);
      }).catch(() => {
        if (active) setTools({ torrents: false, ffmpeg: false, ytDlp: false });
      });
    };
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      active = false;
      window.removeEventListener("focus", refresh);
    };
  }, [open]);
  return tools;
}
