import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";
import { MyPassLogo } from "./MyPassLogo";

interface TitlebarProps {
  title: string;
}

export function Titlebar({ title }: TitlebarProps) {
  const win = getCurrentWindow();

  return (
    <header
      data-tauri-drag-region
      className="h-9 flex items-center justify-between px-3 border-b shrink-0"
      style={{ background: "var(--rail)", borderColor: "var(--border)" }}
    >
      <div data-tauri-drag-region className="flex items-center gap-2 min-w-0">
        <MyPassLogo size={18} />
        <span
          data-tauri-drag-region
          className="text-xs font-semibold truncate"
          style={{ color: "var(--text)" }}
        >
          {title}
        </span>
      </div>

      <div className="flex items-center gap-0.5">
        <button
          type="button"
          onClick={() => win.minimize()}
          className="w-8 h-7 flex items-center justify-center rounded-md hover:bg-black/5 dark:hover:bg-white/10 transition-colors cursor-pointer"
          style={{ color: "var(--muted)" }}
          title="Minimize"
        >
          <Minus size={14} />
        </button>
        <button
          type="button"
          onClick={() => win.toggleMaximize()}
          className="w-8 h-7 flex items-center justify-center rounded-md hover:bg-black/5 dark:hover:bg-white/10 transition-colors cursor-pointer"
          style={{ color: "var(--muted)" }}
          title="Maximize"
        >
          <Square size={12} />
        </button>
        <button
          type="button"
          onClick={() => win.close()}
          className="w-8 h-7 flex items-center justify-center rounded-md hover:bg-red-500 hover:text-white transition-colors cursor-pointer"
          style={{ color: "var(--muted)" }}
          title="Close"
        >
          <X size={14} />
        </button>
      </div>
    </header>
  );
}
