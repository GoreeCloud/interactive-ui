# InteractiveUI for React

Internal document revision: rev.1. External document version: 0.1.0. Last edited: 2026-12-22T12:27:32+00:00.

Draws InteractiveUI interfaces with React 19. Not published yet; build it from this repository. The [example app](../../apps/example) is a complete host.

```tsx
import { goreecloudUi, InteractiveView, useConfirmation } from "@goreecloud/interactive-ui-react";
import "@goreecloud/interactive-ui-react/styles.css";

function Reply({ ui, onRequest }) {
  return <InteractiveView ui={ui} theme={goreecloudUi} onRequest={onRequest} />;
}
```

| Property | Purpose |
| --- | --- |
| `ui` | An interface from the [SDK](../typescript/README.md). It can still be streaming |
| `onRequest` | Receives actions outside the interface; pass them to an `ActionHost` |
| `theme` | Class names from your design system. `goreecloudUi` or your own; the default adds none |
| `components` | Replace or add how a component is drawn |
| `messages`, `locale` | Translate the text the renderer adds, and format numbers |
| `headingLevel` | Level of the topmost heading on your page. Default 2 |

For `goreecloudUi`, load `tokens.css` and `components.css` from `@goreecloud/ui` 1.1 and put the class `gc-app` around your app.

`useConfirmation()` returns `confirm`, for an `ActionHost`, and a `dialog` to render near the root of your app. Never render it inside an interface.

A custom component gets its `node` and `children`. Use `useRender()` to send input, and `show(node, name, context)` to read a property, because a property can be unavailable. Never insert values as HTML.
