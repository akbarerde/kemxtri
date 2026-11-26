import {
  ContextMenuContent,
  ContextMenuGroup,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "@workspace/ui/components/context-menu"

import type { CanvasEditor } from "./use-canvas-editor"
import { useT } from "@/lib/i18n"

/** The workspace's right-click menu: the edits on the selection. */
export function CanvasContextMenu({ editor }: { editor: CanvasEditor }) {
  const t = useT()
  const none = editor.selection.length === 0
  const locked = editor.readOnly
  const grouped = editor.selected.some((e) => e.group !== null)

  return (
    <ContextMenuContent className="w-60">
      <ContextMenuGroup>
        <ContextMenuItem disabled={none || locked} onClick={editor.cut}>
          {t("canvas.cut")}
          <ContextMenuShortcut>Ctrl+X</ContextMenuShortcut>
        </ContextMenuItem>
        <ContextMenuItem disabled={none} onClick={editor.copy}>
          {t("canvas.copy")}
          <ContextMenuShortcut>Ctrl+C</ContextMenuShortcut>
        </ContextMenuItem>
        <ContextMenuItem
          disabled={!editor.canPaste || locked}
          onClick={editor.paste}
        >
          {t("canvas.paste")}
          <ContextMenuShortcut>Ctrl+V</ContextMenuShortcut>
        </ContextMenuItem>
        <ContextMenuItem disabled={none || locked} onClick={editor.duplicate}>
          {t("canvas.duplicate")}
          <ContextMenuShortcut>Ctrl+D</ContextMenuShortcut>
        </ContextMenuItem>
        <ContextMenuItem
          variant="destructive"
          disabled={none || locked}
          onClick={editor.remove}
        >
          {t("common.delete")}
          <ContextMenuShortcut>Del</ContextMenuShortcut>
        </ContextMenuItem>
      </ContextMenuGroup>
      <ContextMenuSeparator />
      <ContextMenuGroup>
        <ContextMenuItem
          disabled={editor.unitCount < 2 || locked}
          onClick={editor.group}
        >
          {t("canvas.group")}
          <ContextMenuShortcut>Ctrl+G</ContextMenuShortcut>
        </ContextMenuItem>
        <ContextMenuItem disabled={!grouped || locked} onClick={editor.ungroup}>
          {t("canvas.ungroup")}
          <ContextMenuShortcut>Ctrl+U</ContextMenuShortcut>
        </ContextMenuItem>
      </ContextMenuGroup>
      <ContextMenuSeparator />
      <ContextMenuSub>
        <ContextMenuSubTrigger disabled={none || locked}>
          {t("canvas.order")}
        </ContextMenuSubTrigger>
        <ContextMenuSubContent className="w-56">
          <ContextMenuItem onClick={() => editor.order("front")}>
            {t("canvas.toFront")}
            <ContextMenuShortcut>Shift+PgUp</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem onClick={() => editor.order("forward")}>
            {t("canvas.forward")}
            <ContextMenuShortcut>Ctrl+PgUp</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem onClick={() => editor.order("backward")}>
            {t("canvas.backward")}
            <ContextMenuShortcut>Ctrl+PgDn</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem onClick={() => editor.order("back")}>
            {t("canvas.toBack")}
            <ContextMenuShortcut>Shift+PgDn</ContextMenuShortcut>
          </ContextMenuItem>
        </ContextMenuSubContent>
      </ContextMenuSub>
      <ContextMenuItem disabled={none || locked} onClick={editor.centerOnPage}>
        {t("canvas.centerOnWristband")}
        <ContextMenuShortcut>P</ContextMenuShortcut>
      </ContextMenuItem>
      <ContextMenuSeparator />
      <ContextMenuItem onClick={editor.selectAll}>
        {t("canvas.selectAll")}
        <ContextMenuShortcut>Ctrl+A</ContextMenuShortcut>
      </ContextMenuItem>
      <ContextMenuItem onClick={editor.fitPage}>
        {t("canvas.zoomPage")}
        <ContextMenuShortcut>Shift+F4</ContextMenuShortcut>
      </ContextMenuItem>
    </ContextMenuContent>
  )
}
