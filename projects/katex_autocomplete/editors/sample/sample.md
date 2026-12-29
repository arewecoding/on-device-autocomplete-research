# KaTeX LSP sample

Synthetic text for the hand trial (design section 15.4).

Type here (items 1, 2, 4 and 5):

A display formula; type `\begin{` on its empty line (item 3):

$$
$$

> A quote with a display formula (item 3):
>
> $$
> $$

- A list item with a display formula (item 3):

  $$
  $$

An unclosed group (item 6): $\frac{a}{b$

No completion in a code span: `$\fr`, nor in this block:

```text
$\fr
```

A math block does complete:

```math

```

An astral character before the cursor (item 9): $𝑥 + $

An existing formula (item 13): $a^2 + b^2 = c^2$
