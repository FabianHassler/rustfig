# Brace mode

## Brace

Key `[`. Draws a brace or a bracket over a span: to group lines of an equation, a part of a diagram or a range on an axis. The button you start with chooses the kind:

- Left, “curly brace”.
- Middle, “square bracket”.
- Right, “round bracket”.

Click the two ends of the span with the same button (“span end”; Shift keeps the span horizontal or vertical). Then move the pointer: the brace follows, reaching from the span to the pointer on that side (its tip, or the bracket's back, lies there); click it again to finish (“set height”). Escape cancels. A brace without height is refused with a message, and the mode waits for another click.

The bar shows the line attributes and **Brace Tip** (tinted: the mode's own), where the curly brace's tip lies along the span, in percent from the first end (start value 50, the middle). The curly brace is a line through its curves, finely divided (it becomes a curve object with the Bézier work); the square bracket is a line of three segments, the round bracket an arc. Each brace is one undo step and an ordinary object afterwards.

A brace is saved as a brace, with its span, height and tip (Save as Fig 3.2 writes the line or arc). Change the drawing inside (recolor one stroke, say) and it is saved as drawn, no longer as a brace.

The icon shows a curly brace.
