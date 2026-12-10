---

title: Extract Default Non-primitive Parameter Value from Memoized Component to Constant
impact: MEDIUM
impactDescription: restores memoization by using a constant for default value
tags: rerender, memo, optimization

---

## Extract Default Non-primitive Parameter Value from Memoized Component to Constant

`memo()` compares the props it receives *before* the component runs, so a default parameter value does not break the memoization of the component that declares it: when the parent omits `onClick`, the prop is `undefined` on both renders and `memo()` skips the render.

The problem appears inside the component: an inline default (array, function or object) is a new instance on every render of that component. Passing it on to a memoized child, or using it as a hook dependency, breaks that child's memoization or re-runs the effect every time.

To address this issue, extract the default value into a constant.

**Incorrect (`onClick` is a new function on every render of `UserAvatar`):**

```tsx
const Avatar = memo(function Avatar({ onClick }: { onClick: () => void }) {
  // ...
})

function UserAvatar({ onClick = () => {} }: { onClick?: () => void }) {
  useEffect(() => {
    // re-runs on every render: `onClick` is never equal to the previous one
  }, [onClick])
  return <Avatar onClick={onClick} /> // memoized child re-renders every time
}
```

**Correct (stable default value):**

```tsx
const NOOP = () => {};

function UserAvatar({ onClick = NOOP }: { onClick?: () => void }) {
  useEffect(() => {
    // runs only when the caller passes a different `onClick`
  }, [onClick])
  return <Avatar onClick={onClick} />
}
```
