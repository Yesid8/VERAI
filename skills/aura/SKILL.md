---
name: aura
description: Write or repair a user interface component in AURA 3.3 (.aura files), and check it with aurac.
---

# Writing AURA

AURA is a small language for components. The compiler decides, before the program runs, whether every
state has a rendering, whether every text can be read on its background and whether every control has a
name. The grammar is Appendix A of the specification, docs/spec/aura-3.3/05-grammar-and-elaboration.md;
the codes are Appendix D, in file 06; Appendix E, in file 07, has twelve programs with their verdicts.

## The loop

1. Write the component. Start from the nearest program under "What to copy".
2. Run `aurac check theme.aura component.aura`. The files make one program.
3. Read the **first** diagnostic: `FILE:LINE:COLUMN: error CODE: message`, and the notes under it. Later
   ones may follow from it.
4. Change what the message says is wrong, and nothing else. Go to 2.
5. Stop when the exit status is 0. A warning does not reject the program, but read it: it says that the
   program probably does not do what you meant.

Exit status 1 means rejected. Status 2 means that nothing was decided: a file could not be read, or the
command needs something that does not exist yet. It is not an acceptance.

What `aurac` checks today is less than what the specification says, and it prints the difference when it
accepts a program. Do not report a check that it did not make.

If you cannot repair a program, say so and show the diagnostic. A program that is rejected with an honest
message is a better answer than one that passes because something was taken out.

## What you must not do to pass

These make the diagnostic go away and the component worse for a person:

| Do not | Because |
|---|---|
| Remove a state or a transition when its clause is missing (UI-602) | The state happens anyway: a request still fails, and now nobody is told. Write the clause. |
| Cover several states with one `render =>` that looks the same in all (UI-615) | The person cannot tell a failure from an empty answer. |
| Weaken a prop: `NonEmptyStr` to `Str`, or a refinement to `Int` (UI-706, UI-901) | The requirement moves to nobody. Give the caller a value that has it. |
| Put a value in place of one that is wrong, as `None => 0` or `None => Nil` does (UI-906) | A wrong price looks like a price. Show that the value could not be read. |
| Add an escape: `extern component`, `extern style`, `fail_open` (UI-191) | Nothing is checked behind it. A person allows each one in `aura.json`; that file is not yours to change. |
| Give a control `aria-hidden`, `role="none"` or `tabindex="-1"` to silence a rule (UI-716, UI-718) | The control is there, and somebody cannot reach it. |
| Write a label that says nothing, such as `aria-label="button"` | No rule notices, and a screen reader reads it aloud. |

And do not write that a component satisfies an accessibility standard. The rules support some of its
criteria; they do not decide any.

## Habits from React that fail here

| Instead of | Write |
|---|---|
| `useState`, `setCount(count + 1)` | `signal count : Int = 0`, and `count := read count + 1` |
| using `count` as a value | `read count`. A signal is not a value: it cannot be an argument, a field or a result (UI-404). |
| `useMemo` with a list of dependencies | `derive total : Int = f(read items)`. It may only read (UI-403). |
| `useEffect` to load something | a machine, an entry reaction (`on res enter Loading => ..`) and a clause for each state |
| `isLoading && isError` as two Booleans | one `fsm`: the states that cannot be together cannot be written |
| `className`, `style={..}` | a `style` block that names nodes, `@card { surface: panel  ink: fg }`, with tokens of the theme (UI-721) |
| `onChange` on a field | `onInput` on a text field, `onToggle` on a checkbox (UI-105). A field always has its value and its handler (UI-103). |
| `onClick={() => save()}` | `onClick={save ()}`, or `onClick={fn(u: Unit) => save ()}` |
| `{cond && <p/>}` | `if cond { <p>"x"</p> }` |
| `{items.map(i => <li key={i.id}/>)}` | `for i in read items key i.id { <li>{i.title}</li> }` (UI-102) |
| text without quotes, `<p>Hello</p>` | `<p>"Hello"</p>`, and `<p>"Hello, " {name}</p>` |
| `undefined`, `null` | `Option t`: `None` or `Some(x)`, taken apart with `match` |
| an optional prop given its bare value | `hint={Some("x")}`: inside the component an optional prop is an `Option` |
| `===`, `!==`, `` `${a}` `` | `=`, `!=`, `a ++ b` |

Three more that surprise:

- **A function says what it does.** The type `(Unit -w-> Unit ! <sig.write>)` is a function that may write
  signals and do nothing else. A handler that also reads needs `<sig.read, sig.write>` (E-403).
- **Declarations are not separated by the end of the line.** Props, context fields and telemetry fields
  take commas; tokens, style properties and states of a style take none.
- **The words of the language are not names.** `send`, `key`, `event`, `row`, `total` or `w` cannot name a
  prop, a signal, a field or a node (E-105).

## Forms that are accepted with another meaning

The compiler cannot tell that you meant something else. Look for these before you finish.

- **`render when m in _`** covers every state that is left, also the ones you forgot. Coverage (UI-602) is
  then satisfied and says nothing. Name the states, and leave `_` for those that really look the same.
- **`match x with | A => .. | _ => .. end`** hides a constructor that somebody adds later.
- **An event that a state does not take is dropped in silence.** `send m.Submit` in a state without a
  transition on `Submit` does nothing, which is how a double submission is prevented and also how a button
  does nothing when it is pressed. The note UI-616 lists the cases: read it.
- **A guard without an "otherwise"** drops the event when it is false. Transitions are tried in order, so a
  last one without a guard is the other case.
- **A clamp**, `if n > 8 then 8 else n`, shows a person a number that they did not ask for.
- **`if` extends to the right.** In `a := if c then 1 else 2; b := 3` the last write is part of the `else`.
  Write `a := (if c then 1 else 2); b := 3`.
- **`onKeyDown` with one key.** A list that answers only to `ArrowDown` cannot be walked back.

## What to copy

The examples below use these themes. Every program needs at least one, and all themes declare the same
tokens (UI-720).

```aura theme
theme Light {
  bg: #ffffff        fg: #1a1a1a        panel: #f2f4f7     accent: #0b5fff
  onAccent: #ffffff  edge: #667085      danger: #b42318
  body: text(16px, regular)   head: text(24px, bold)
  hit: 44px   s1: 4px   s2: 8px   s3: 16px   wide: 240px
}
theme Dark {
  bg: #101418        fg: #f2f4f7        panel: #1d2939     accent: #84adff
  onAccent: #101418  edge: #98a2b3      danger: #fda29b
  body: text(16px, regular)   head: text(24px, bold)
  hit: 44px   s1: 4px   s2: 8px   s3: 16px   wide: 240px
}
```

**Something the person changes: a signal.** A button needs a surface, an ink, a focus colour and a size.

```aura accepted
component Counter {
  props { label : NonEmptyStr }
  signal count : Int = 0
  style {
    @card { surface: panel  pad: s3  layout: column  gap: s2 }
    @text { ink: fg  text: body }
    @add  { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
  }
  render =>
    <div @card>
      <p @text role="status">{label} ": " {read count}</p>
      <button @add type="button" onClick={count := read count + 1}>"Add one"</button>
    </div>
}
```

**A field.** The value and the handler go together, and the label names the node.

```aura accepted
component NameField {
  props { onName : (Str -w-> Unit ! <sig.write>) }
  signal name : Str = ""
  style {
    @form  { surface: panel  pad: s3  layout: column  gap: s1 }
    @lbl   { ink: fg  text: body }
    @field { surface: bg  ink: fg  text: body  border: edge  focus: accent  size: wide hit  pad: s2 }
  }
  render =>
    <div @form>
      <label @lbl for={@field}>"Your name"</label>
      <input @field type="text" value={read name} onInput={fn(v: Str) => name := v; onName(v)}/>
    </div>
}
```

**A list.** Each item has a key, which is an `Int` or a `Str` that belongs to the item. The empty list has
its own text.

```aura accepted
alias Task = { id : Int, title : NonEmptyStr, finished : Bool }

total def pending(ts: List Task) : Int =
  match ts with
  | Nil => 0
  | Cons(t, rest) => if t.finished then pending(rest) else 1 + pending(rest)
  end

component Tasks {
  props { tasks : List Task }
  style {
    @card { surface: panel  pad: s3  layout: column  gap: s2 }
    @text { ink: fg  text: body }
  }
  render =>
    <div @card>
      match tasks {
        | Nil => { <p @text>"No tasks yet."</p> }
        | Cons(first, rest) => {
            <ul>
              for t in tasks key t.id { <li @text>{t.title}</li> }
            </ul>
          }
      }
      <p @text role="status">"Pending: " {pending(tasks)}</p>
    </div>
}
```

**Something that is loaded: a machine.** `Resource` is in the prelude: `Idle`, `Loading`, `Ready` and
`Failed`. Each state has a clause that a person can tell from the others, the reaction answers in every
case, and the focus goes to what replaces the button.

```aura accepted
component Quote {
  props { source : Url }
  machine res : Resource
  on res enter Loading =>
    do Dom.restoreFocus (@wait);
    let r = do Fetch.request ({ method = "GET", url = source, headers = Nil, body = "" }) in
    if r.status = 200 then send res.Resolve(r.body)
    else send res.Reject("the server answered with an error")
  on res enter Failed => do Dom.restoreFocus (@again)
  on res enter Ready => do Dom.restoreFocus (@quote)
  mount => send res.Load
  unmount (u) => ()
  style {
    @card  { surface: panel  pad: s3  layout: column  gap: s2 }
    @text  { ink: fg  text: body }
    @wait  { ink: fg  text: body  focus: accent }
    @wrong { ink: danger  text: body }
    @quote { ink: fg  text: body  focus: accent }
    @again { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
  }
  render when res in Idle => <div @card><p @text>"Nothing loaded yet."</p></div>
  render when res in Loading =>
    <div @card><p @wait role="status" tabindex="-1">"Loading."</p></div>
  render when res in Failed =>
    <div @card>
      <p @wrong role="alert">"Could not load: " {res.ctx.error}</p>
      <button @again type="button" onClick={send res.Load}>"Try again"</button>
    </div>
  render when res in Ready =>
    <div @card><p @quote tabindex="-1">{res.ctx.body}</p></div>
}
```

**Steps of the program's own: an `fsm`.** The first state is the initial one. The last transition on
`Send`, without a guard, is the "otherwise": without it the button would do nothing.

```aura accepted
total def filled(s: Str) : Bool = s != ""

fsm Message {
  states { Writing, Sent }
  events { Edit(Str), Send, Again }
  context { text : Str = "", tried : Bool = false }
  transitions {
    Writing -Edit(v)-> Writing { set text = v }
    Writing -Send->    Sent    when filled(text) { set tried = false }
    Writing -Send->    Writing { set tried = true }
    Sent    -Again->   Writing { set text = "" }
  }
}

component Contact {
  props { }
  machine m : Message
  on m enter Sent => do Dom.restoreFocus (@again)
  on m enter Writing => do Dom.restoreFocus (@field)
  style {
    @card  { surface: panel  pad: s3  layout: column  gap: s2 }
    @lbl   { ink: fg  text: body }
    @why   { ink: danger  text: body }
    @field { surface: bg  ink: fg  text: body  border: edge  focus: accent  size: wide hit  pad: s2 }
    @go    { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
    @again { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
  }
  render when m in Writing =>
    <form @card aria-label="Contact" onSubmit={send m.Send}>
      <label @lbl for={@field}>"Message"</label>
      <input @field type="text" value={m.ctx.text} aria-invalid={m.ctx.tried}
             aria-describedby={@why} onInput={fn(v: Str) => send m.Edit(v)}/>
      if m.ctx.tried { <p @why role="alert">"Write something first."</p> }
      <button @go type="submit">"Send"</button>
    </form>
  render when m in Sent =>
    <div @card>
      <p @lbl role="status">"Sent. Thank you."</p>
      <button @again type="button" onClick={send m.Again}>"Write another"</button>
    </div>
}
```

**For more**, copy from Appendix E: a notice that goes away by itself, with a clock (E.2); a list of
options with the arrow keys (E.4); a dialog over a page, with two machines that move together (E.10); a
layout for narrow screens (E.11).

## Two mistakes, with their diagnostics

A state without a clause, UI-602 (from milestone S-M1):

```aura rejected UI-602
fsm Light { states { Off, On } events { Flip } transitions { Off -Flip-> On  On -Flip-> Off } }
component Lamp {
  props { }
  machine m : Light
  style { @b { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit } }
  render when m in Off => <button @b type="button" onClick={send m.Flip}>"Turn on"</button>
}
```

A handler that does more than the type of the prop says, E-403. The repair is in the type of the prop, which
says what callers may give: `<sig.read, sig.write>`.

```aura rejected E-403
component Step {
  props { onStep : (Unit -w-> Unit ! <sig.write>) }
  style { @b { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit } }
  render => <button @b type="button" onClick={onStep}>"Next"</button>
}
component Wizard {
  props { }
  signal n : Int = 1
  render => <div><Step onStep={fn(u: Unit) => n := read n + 1}/></div>
}
```
