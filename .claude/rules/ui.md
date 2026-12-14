---
paths:
  - "apps/web/src/components/**"
  - "apps/web/src/app/**/*.tsx"
---

# Web UI

- Components come from shadcn (base-nova on Base UI). Add a missing one with `bunx shadcn@latest add <name>` in `apps/web`; never hand-write a button, input, dialog or card.
- Theme tokens only (`bg-surface`, `bg-muted`, `text-muted-foreground`, ...). The shadcn lint rules reject raw colors and inline styles.
- Hierarchy: labels and counts are `text-muted-foreground`; values, names and menu rows keep the default foreground. Inputs, selects and textareas use the muted background.
- Show a folder as `folderLabel()` ("K-pop › TWICE"), never its raw path.
- Looks follow the design canvas ("Hyve main screens" artifact); behavior and data follow the plan. A screen the canvas lacks is built in the same style and named in the report.
- React Compiler is on: no manual `useMemo` / `useCallback`.
