# The mouse

xfig is drawn with three mouse buttons, and almost every mode gives each button a different job (left: the main action, middle: a variation, right: cancel or another variation). RustFig keeps that exactly. The mouse-and-keys strip in the top strip always shows what the three buttons do right now: the left button's job at the left, the middle one's above, the right one's at the right.

![The mouse-and-keys strip in Polyline mode: left first point (drag: a line)](../images/window/mouse-indicator-polyline-light.png)

It follows the mode and the step you are in. In Move mode the same three buttons move an object, move it only horizontally or vertically, and move a region:

![The mouse-and-keys strip in Move mode: left move object, middle horiz/vert move, right move region](../images/window/mouse-indicator-move-light.png)

Hold Shift and it shows the Shift meanings; Shift only constrains, for example “add point at 45°” in Polyline mode.

## Getting three buttons

<!-- os: mac -->
| Mouse | Left | Middle | Right |
|---|---|---|---|
| Three-button mouse | left button | middle button (wheel click) | right button |
| Trackpad or one-button mouse | click | Option+click | Control+click, Cmd+click or a two-finger click |

<!-- os: linux windows -->
| Mouse | Left | Middle | Right |
|---|---|---|---|
| Three-button mouse | left button | middle button (wheel click) | right button |
| Two-button mouse | left button | left and right buttons together (a chord) | right button |
| Keyboard substitute | click | Alt+click | (none: Ctrl+click is xfig's zoom, see [Zoom and view](view.md)) |

The chord works like xfig on a two-button mouse: press both buttons within a moment of each other.
<!-- os: end -->

**Settings › Mouse and trackpad** chooses which modifier + click is the middle and which the right button: one check box per modifier and button (Option/Alt, Control/Ctrl, and Cmd on macOS), none to all on. A modifier on for both buttons is marked with ⚠ and gives the middle button. A modifier that is not a button keeps its meaning with a click: Ctrl+click is xfig's zoom box; on macOS, where Control+click is the right button, View > Zoom box (key W) draws it.

<!-- os: mac -->
Option with the right button is the middle button too, as in xfig. Option and Cmd are only these substitutes: no mode gives a click with Option or Cmd a meaning of its own. The modifiers that change what a button does are Shift and Ctrl (the Control key).
<!-- os: linux windows -->
Alt with the right button is the middle button too, as in xfig. Alt is only this substitute: no mode gives a click with Alt a meaning of its own. The modifiers that change what a button does are Shift and Ctrl.
<!-- os: end -->

## What the buttons do

The three functions of each mode are listed in the mode's section ([shapes](draw-shapes.md), [splines](draw-splines.md), [move, copy, delete](select-move.md) and the other editing topics). Typical patterns:

- Drawing point by point (Polyline, the splines): left adds the next point (a press-drag draws one line or freehand), middle finishes open, right finishes closed. Other drawing modes: left starts the shape, middle is a variation (from the center); Escape cancels.
- Editing: left acts on the object clicked, middle often acts on a copy or restricts a move to horizontal or vertical, right is a variation or region action.
- Regions: a click on empty canvas marks a region: with the left button (Group's tagging, Delete, Update) a rectangle, by two corners or a drag; with the middle or right button (Move's copy region, the points region in Points) two corners make a rectangle, and pressing and dragging draws a free-hand loop (the lasso). Everything inside is used.

## Shift

Holding Shift changes a button's job in some modes. While Shift is held, the mouse-and-keys strip shows the Shift meanings (likewise Ctrl, and Ctrl+Shift, show those buttons' meanings):

- While drawing a polyline or spline, Shift keeps the new point at 45 degree steps from the last one (“add point at 45°”, “finish open at 45°”, “finish closed at 45°”). While drawing an arc, Shift+left removes the last point ("del point"); Backspace does that everywhere.
- Box, Rounded box, Picture: Shift makes a square (left: corner to corner, middle: from the center).
- Edit: Shift+middle shows the object's comments in the status line.
- Locate object: in every mode that picks an object (Move, Delete, Edit, Flip, Rotate, Scale, Convert, Align, Group, Join/Split, Chop, Trim, Points, Update, Arrow, Tangent, Find properties), Shift+left click highlights the object under the pointer (its markers turn filled) without acting on it. Shift+left again highlights the next object under the pointer, front to back; after the last one the pointer position itself is marked, and the next Shift+left starts over. A click without Shift then acts on the highlighted object, not on the front-most one. This is how you reach an object hidden under another one. Changing the mode forgets the highlight. Shift+middle and Shift+right do nothing in these modes (xfig locates with every button; RustFig keeps them free for later use), except where xfig gives them their own meaning: in Edit Shift+middle shows the object's comments, and in Rotate and Flip Shift+right sets the center or anchor, like the right button.

## Ctrl

Holding Ctrl (the Control key on every system) shows xfig's zoom functions: left starts a zoom box, middle pans to the origin, right unzooms ([Zoom and view](view.md)). With Ctrl and Shift in the editing modes, a click on a spline point changes its shape factor ([Splines](draw-splines.md)); in the drawing modes Ctrl+Shift does what Shift does. A Ctrl click while a tool is at work (a box under way, say) does nothing, as in xfig, and neither does its release.

The three buttons never share a job within one set of keys: where xfig gives two buttons the same function (Locate Object on all three buttons in the editing modes with Shift, the ellipse modes finished by either of two buttons), RustFig leaves the extra buttons unassigned. A drag is finished with the button that started it.

## Markers and tags

In the editing modes small hollow squares (markers) sit on every object the mode can act on, so you see what to click. Markers stay while a mode waits for its next click (Join's second end, Chop's log, Align's object). Tagged objects show filled markers: objects you tagged with Group or selected with Select, and the parts of a compound broken with Group's right button. Only Select and Group tag objects; the other modes act on the object you click and leave the tags as they are, so drawing or editing never tags anything by itself.

## Clicking and dragging

Most placing operations work either way: press, drag and release, or click once to start and click again to finish. A click without movement picks the object under the pointer; the pointer picks within a few screen pixels of the line.

## Wheel and trackpad

Scrolling pans the canvas. Ctrl+scroll (⌘+scroll on macOS) zooms as xfig does: one step of the Zoom In and Zoom Out sequence (1, 1.41, 2, 2.83, 4, ...) per wheel notch, keeping the point under the pointer in place; pinching zooms continuously; and holding Space while dragging pans. On a touch screen, two fingers pan and pinch zooms, and holding one finger still for half a second acts as the right mouse button.
