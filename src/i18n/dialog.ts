/**
 * As janelas nativas do Tauri (abrir/salvar/perguntar) com título, mensagem e nomes de filtro no
 * idioma da interface. Mesma assinatura de `@tauri-apps/plugin-dialog`.
 */
import * as dialog from "@tauri-apps/plugin-dialog";
import { tr } from "./index";

type Filters = { name: string; extensions: string[] }[] | undefined;
const filters = (f: Filters) => f?.map((x) => ({ ...x, name: tr(x.name) }));
const opts = <T extends { title?: string; filters?: Filters; okLabel?: string; cancelLabel?: string }>(o?: T): T | undefined => {
  if (!o) return o;
  const out: T = { ...o };
  if (o.title !== undefined) out.title = tr(o.title);
  if (o.filters !== undefined) out.filters = filters(o.filters);
  if (o.okLabel !== undefined) out.okLabel = tr(o.okLabel);
  if (o.cancelLabel !== undefined) out.cancelLabel = tr(o.cancelLabel);
  return out;
};

/** `open` com textos traduzidos. */
export const open: typeof dialog.open = ((o?: dialog.OpenDialogOptions) => dialog.open(opts(o))) as typeof dialog.open;
/** `save` com textos traduzidos. */
export const save: typeof dialog.save = (o) => dialog.save(opts(o));
/** `ask` com textos traduzidos. */
export const ask: typeof dialog.ask = (m, o) => dialog.ask(tr(m), typeof o === "string" ? tr(o) : opts(o));
/** `confirm` com textos traduzidos. */
export const confirm: typeof dialog.confirm = (m, o) => dialog.confirm(tr(m), typeof o === "string" ? tr(o) : opts(o));
/** `message` com textos traduzidos. */
export const message: typeof dialog.message = (m, o) => dialog.message(tr(m), typeof o === "string" ? tr(o) : opts(o));
