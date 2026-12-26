# Per-object extras in the model (V3 sketch, 2026-12-26; answered by the owner the same day)

The last V3 slice: room in the model for what an object carries beyond xfig's
fields. `docs/fig4.md` already decides what the file stores (section 4: `name`,
`style`, `sketch`, `decoration`, `pen-opacity`, `id`; section 12: unknown
properties and child nodes are kept and written back). This sketch decides how
the model holds them. Nothing here changes the format.

## Today

`Object { id, comments, kind }`. RustFig's additions travel as comment lines:

| Addition | Where it lives now |
|---|---|
| name | `# rustfig-name:` comment, parsed where needed |
| installed font | `Text::local_font` (a field, written as `# rustfig-font:`) |
| plot | a compound with `# rustfig-plot:`, `-points:`, `-yerr:`, `-part:` comments |
| dimension line | a compound with a `Dimension line:` comment |

Comments that carry data are fragile: one user edit of the comment breaks
the feature. The model also has nowhere to keep sketch, decoration, a style
link or a newer file's unknown properties.

## Proposal

### 1. Attributes go into `Style`, extras into `Object`

- **Attributes** behave like line width and color: the indicator sets them,
  Update copies them, Find matches them, a named style holds them. They go
  into `Style`, next to the existing fields: `pen_opacity` (V23), fill `level`
  and `opacity` (V18), `sketch` and `decoration` (see question 1).
- **Extras** belong to the one object and are never copied by Update: the
  name, the style link, and unknown content. They go into a new field:

```rust
pub struct Object {
    pub id: ObjectId,
    pub comments: Vec<String>,
    pub kind: ObjectKind,
    /// None for nearly every object: one pointer, no cost at 190k objects.
    pub extras: Option<Box<Extras>>,
}

pub struct Extras {
    /// fig4 `name` (today's `rustfig-name:` comment).
    pub name: Option<String>,
    /// fig4 `style`: the named style this object follows (V19).
    pub style: Option<String>,
    /// fig4 §12: properties and child nodes a newer 4.x wrote that this
    /// version does not know, kept and written back unchanged.
    pub unknown: Vec<RawNode>,
}

/// A format-neutral copy of an unknown KDL node (the model does not depend
/// on the kdl crate: layering).
pub struct RawNode {
    pub name: String,
    pub args: Vec<String>,
    pub props: Vec<(String, String)>,
    pub children: Vec<RawNode>,
}
```

The field is boxed and optional because most objects have no extras, and
`ObjectKind` just grew with `Color` (clippy's large-enum check fired on V3's
colors). Accessors `name()`, `set_name()` and so on hide the box. Undo, the
guard and copy/paste take the extras along with the object, as they do with
comments.

### 2. Comments stop carrying data

- The Fig 3.2 reader moves `rustfig-name:` into `extras.name`, as it already
  moves `rustfig-font:` into `Text::local_font`. The writer turns it back
  into the comment, so xfig and 0.9 keep it. Users no longer see data lines
  among their comments.
- Plots and dimension lines stay compounds with their comments for now. They
  become their own object kinds (`plot`, `dimension`, `link`, `axes`, …,
  fig4 §7) with the modes that make them (V16, V22). V3 only leaves room for
  them; it does not add the kinds.

### 3. Fig 3.2 and the change list

Save as Fig 3.2 writes the name as today's comment. It drops sketch,
decoration, opacities, the style link and unknown content (the style's
values stay on the object), and names each drop in its list of changes
(V6).

### 4. Commands

- `object.set_attributes` takes `name` (as now), and `sketch`, `decoration`
  and the opacities when they come.
- `object.get` reports the extras.
- Find matches `name` (as now).
- Fuzz tests cover the new parameters and hostile `RawNode` trees: capped
  depth and size, as the reader caps.

## Questions for the owner (answered 2026-12-26)

Decided: sketch and decoration are **attributes** (in `Style`); the figure's sketch switch **and** a per-object override, both.

1. **Sketch and decoration: attributes or extras?** fig4 lists them with the
   common properties. Recommended: attributes (in `Style`). The indicator
   sets them for new objects, Update copies them, a style can hold
   "sketched". The alternative is per-object extras set only in the Edit
   panel.
2. **The sketch option of the whole figure (H1)** would then be a figure
   setting that new objects take as their default. Recommended: keep both:
   the figure's switch turns sketch on for everything, and an object's own
   value overrides it.
3. **Unknown content in the 0.99 line:** fig4 §12 keeps unknown 4.x content.
   For Fig 3.2 files nothing changes: unknown comments are comments already.
   No question, noted for completeness.

## Size

About 4 h after the answers: the field and accessors, the name moved out of
comments (reader, writer, commands, Edit panel, Find), `RawNode` with caps
and fuzz tests, docs. The `Style` attributes come with their tasks (V18,
V23, H1/V13).
