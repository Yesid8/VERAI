> AURA 3.3 specification --- file 8 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX E: EXAMPLE PROGRAMS (ACCEPTANCE SET)

Eleven complete programs in the 3.3 grammar, and a register of programs that are accepted and wrong (E.12). They are executable acceptance criteria, not illustrations: each must parse with Appendix A, be accepted or rejected exactly as its comments say, and build its stories and tests. E.2, E.4, E.5, E.8, E.10 and E.11 are in the S-profile and must build at the S-gate; all eleven must build at E-M1.

What has been checked mechanically: every program below, and the prelude extension of B.1 and B.2, was parsed by a recogniser written directly from Appendix A of this specification and Appendix A of VERAI 5.1 (`tools/grammar_check.py`). That check found the two grammar defects of finding R-24. What has not: no verdict --- accepted, rejected, the code, the inferred signature --- was produced by a tool, because no checker exists yet. Elaborations of E.1, E.4, E.6 and E.10, written by hand from B.3, were accepted by `veraic check` (Appendix B). The contrast ratios were computed; everything else was derived by hand. Lines beginning `-- REJECTED:` describe the variant that must fail and the code it must fail with; each such variant is a separate golden test. `-- WARNING:` and `-- NOTE:` lines describe what an accepted program is told; an ACCEPTED program gives no warning that its comment does not name (regression R-39). The examples are also what a model copies when it learns the language, as the pilot showed, so in 3.3 the programs themselves were repaired where they were accepted and of no use to somebody: in 3.2 the listbox of E.4 could be used only with a pointer, the button of E.11 did nothing, E.3 ignored a wrong address in silence, and E.8 showed an answer that it could not read as an empty list. The old forms are kept as variants.

## E.0 Shared themes

All examples use this theme set. The ratios in the comments are computed by C.1 and rounded down; they are part of the golden contrast set.

```
theme Light {
  bg: #ffffff        fg: #1a1a1a        panel: #f2f4f7     panelHover: #e4e7ec
  accent: #0b5fff    onAccent: #ffffff  edge: #667085      track: #d0d5dd
  danger: #b42318    hint: #667085
  body: text(16px, regular)   small: text(14px, regular)   head: text(24px, bold)
  hit: 44px   s1: 4px   s2: 8px   s3: 16px   barw: 240px   barh: 24px
}
theme Dark {
  bg: #101418        fg: #f2f4f7        panel: #1d2939     panelHover: #344054
  accent: #84adff    onAccent: #101418  edge: #98a2b3      track: #344054
  danger: #fda29b    hint: #475467
  body: text(16px, regular)   small: text(14px, regular)   head: text(24px, bold)
  hit: 44px   s1: 4px   s2: 8px   s3: 16px   barw: 240px   barh: 24px
}
-- pair                Light   Dark     needed
-- fg / bg             17.40   16.78    4.5
-- fg / panel          15.79   13.34    4.5
-- fg / panelHover     14.03    9.49    4.5
-- onAccent / accent    5.12    8.28    4.5
-- danger / bg          6.57    9.52    4.5
-- danger / panel       5.96    7.57    4.5
-- accent / bg          5.12    8.28    3.0
-- accent / panel       4.65    6.58    3.0
-- accent / track       3.47    4.68    3.0
-- edge / bg            4.97    7.18    3.0
-- edge / panel         4.51    5.70    3.0
-- hint / panel         4.51    1.91    4.5   <- fails in Dark (used by E.5)
```

## E.1 Progress: refined prop, a bar drawn from its value, degradation

```
component Progress {
  props {
    progress  : Percentage,
    ariaLabel : NonEmptyStr
  }
  style {
    @track   { surface: track  border: edge  fill: accent  size: barw barh }
    @unknown { ink: fg  text: body }
  }
  degradation {
    on refinement_failure(progress)  => fallback render
        <p @unknown role="status">"Progress unavailable"</p> fail_closed
    on refinement_failure(ariaLabel) => fallback render
        <p @unknown role="status">"Progress unavailable"</p> fail_closed
  }
  render =>
    <div @track role="progressbar" aria-label={ariaLabel}
         aria-valuemin={0} aria-valuemax={100} aria-valuenow={progress}/>
}
-- ACCEPTED. R2: fill accent on track 3.47 / 4.68; the generator draws the bar, as wide as aria-valuenow says (5.2). R7: progressbar named by a NonEmptyStr.
-- Inferred signature: requires surface in { bg, panel, panelHover, onAccent, track }
--   (the fallback text is fg on the context surface); provides roots { progressbar, status }.
-- REJECTED: fail_open on ariaLabel                      -> UI-902 (NonEmptyStr is a11y-tagged)
-- REJECTED: `fallback value (if it < 0 then 0 else 100) fail_open` on progress -> UI-902 (progress is used in aria-valuenow:
--   150 would be announced as 100, complete)
-- REJECTED: @track without `fill`                       -> UI-709
-- REJECTED: a child inside the progressbar              -> UI-718
-- REJECTED: `fallback value "n/a" fail_closed`          -> UI-904 (fail_closed needs the render form)
-- REJECTED: removing the ariaLabel clause, with a caller passing a Str -> UI-901
-- REJECTED: aria-label={"" }, and aria-label={" "}      -> UI-706 (not provably non-empty)
```

## E.2 ToastLifecycle: timed machine, state-indexed rendering

```
fsm ToastLifecycle {
  states { Hidden, Entering, Visible, Leaving }
  events { Show, Dismiss }
  clock c
  transitions {
    Hidden   -Show->          Entering { reset c }
    Entering -after(180ms)->  Visible  { reset c }
    Visible  -after(4000ms)-> Leaving  { reset c }
    Visible  -Dismiss->       Leaving  { reset c }
    Leaving  -after(220ms)->  Hidden
  }
  invariants { Entering: c <= 180ms; Visible: c <= 4000ms; Leaving: c <= 220ms }
}

component Toast {
  props { message : NonEmptyStr }
  machine life : ToastLifecycle
  on life enter Hidden => do Dom.restoreFocus (@open)
  style {
    @open  { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
    @box   { surface: panel  ink: fg  text: body  border: edge  pad: s3
             layout: row  gap: s2  layer: overlay }
    @close { surface: panel  ink: fg  text: body  border: edge  focus: accent  size: hit hit
             on hover { surface: panelHover } }
  }
  render when life in Hidden =>
    <div>
      <button @open onClick={send life.Show}>"Show notice"</button>
    </div>
  render when life in _ =>
    <div>
      <button @open onClick={send life.Show}>"Show notice"</button>
      <div @box role="status">
        {message}
        <button @close aria-label="Dismiss" onClick={send life.Dismiss}><span aria-hidden={true}>"x"</span></button>
      </div>
    </div>
}
-- ACCEPTED. Theorem 4.4: min after-literal <= bound in Entering (180), Visible (4000), Leaving (220).
-- Stories: 4 (one per state). Playwright: 5 transitions, 3 of them timed.
-- Focus: a notice does not take the focus when it appears. When it goes away with the focus on its button, the focus goes
--   to the button that is still there; if the person is somewhere else, restoreFocus does nothing (2.7).
-- NOTE UI-615: Entering, Visible and Leaving look the same. NOTE UI-616: Show is dropped in those three states, and
--   Dismiss in Entering and Leaving. Report, part 1: Visible has a control and ends after 4000ms.
-- REJECTED: `Visible -after(5000ms)-> Leaving` as the only exit of Visible -> UI-605
-- REJECTED: dropping `{ reset c }` on `Hidden -Show-> Entering`            -> UI-612
-- REJECTED: removing the second render clause                              -> UI-602 (Entering, Visible, Leaving)
-- REJECTED: removing `surface` from @box (an overlay node)                -> UI-702
-- REJECTED: removing `aria-label`                                         -> UI-706 (hidden text is not a name)
-- REJECTED: `role="none"`, or `tabindex="-1"`, on @close                  -> UI-718; UI-716
-- REJECTED: `on focus { ink: edge }` added to @close                      -> UI-703: with the focus and under the pointer,
--   edge on panelHover is 4.01 in Light and 4.06 in Dark. Each state alone passes (4.51 and 14.03 in Light).
-- WARNING:  `>"x"</button>`, the sign not hidden                          -> UI-729 (what is seen is not in the name)
-- WARNING:  removing the entry reaction                                   -> UI-617 (@close goes with the focus on it)
```

## E.3 Checkout: guards, double-submit by FSM, telemetry with PII gating

```
alias Order = { email : Str, gift : Bool, amount : Money }

telemetry CheckoutFlow {
  event "checkout_submitted" { cartSize : Int, amount : Money }
  event "checkout_contact"   { email : pii Str }
}

total def validEmail(s: Str) : Bool = strContains(s, "@")

def orderRequest(email: Str, gift: Bool, amount: Money) : Request =
  { method = "POST", url = "https://shop.example/api/orders", headers = Nil,
    body = encode[Order]({ email = email, gift = gift, amount = amount }) }

fsm CheckoutForm {
  states { Editing, Submitting, Done, Failed, Blocked }
  events { EditEmail(Str), SetGift(Bool), Submit, Resolve, Reject }
  context { email : Str = "", gift : Bool = false, attempts : Int = 0, tried : Bool = false }
  transitions {
    Editing    -EditEmail(v)-> Editing    { set email = v }
    Editing    -SetGift(v)->   Editing    { set gift = v }
    Editing    -Submit->       Submitting when validEmail(email) { set attempts = attempts + 1; set tried = false }
    Editing    -Submit->       Editing    { set tried = true }             -- otherwise: say what is wrong
    Submitting -Resolve->      Done
    Submitting -Reject->       Failed
    Failed     -EditEmail(v)-> Editing    { set email = v }
    Failed     -SetGift(v)->   Editing    { set gift = v }
    Failed     -Submit->       Submitting when attempts < 3 { set attempts = attempts + 1 }
    Failed     -Submit->       Blocked                                      -- otherwise: stop, and say so
  }
}

component Checkout {
  props {
    amount   : Money,
    cartSize : Int,
    consent  : Cap[Consent]
  }
  machine form : CheckoutForm
  on form enter Submitting =>
    emit CheckoutFlow."checkout_submitted" { cartSize = cartSize, amount = amount };
    emit CheckoutFlow."checkout_contact" { email = form.ctx.email };
    let r = do Fetch.request (orderRequest(form.ctx.email, form.ctx.gift, amount)) in
    if r.status = 200 then send form.Resolve else send form.Reject
  on form enter Done => do Dom.restoreFocus (@done)
  on form enter Blocked => do Dom.restoreFocus (@stop)
  style {
    @form  { surface: panel  pad: s3  layout: column  gap: s2 }
    @lbl   { ink: fg  text: body }
    @email { surface: bg  ink: fg  text: body  border: edge  focus: accent  size: barw hit  pad: s2 }
    @gift  { surface: bg  ink: fg  border: edge  focus: accent  size: hit hit }
    @err   { ink: danger  text: body }
    @wrong { ink: danger  text: body }
    @stop  { ink: danger  text: body  focus: accent }
    @pay   { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2
             on disabled { surface: track  ink: fg } }
    @done  { ink: fg  text: body  focus: accent }
  }
  degradation {
    on refinement_failure(amount) => fallback render
        <p @err role="alert">"The order total is unavailable."</p> fail_closed
  }
  render when form in Done =>
    <p @done role="status" tabindex="-1">"Order placed. Thank you."</p>
  render when form in Blocked =>
    <p @stop role="alert" tabindex="-1">"Payment failed three times. Nothing was charged. Please call us."</p>
  render when form in _ =>
    <form @form aria-label="Checkout" onSubmit={send form.Submit}>
      <label @lbl for={@email}>"Email address"</label>
      <input @email type="email" value={form.ctx.email}
             aria-invalid={form.ctx.tried && !validEmail(form.ctx.email)} aria-describedby={@wrong}
             onInput={fn(v: Str) => send form.EditEmail(v)}/>
      if form.ctx.tried && !validEmail(form.ctx.email) {
        <p @wrong role="alert">"Write an address with an @."</p>
      }
      <label @lbl for={@gift}>"This is a gift"</label>
      <input @gift type="checkbox" checked={form.ctx.gift}
             onToggle={fn(v: Bool) => send form.SetGift(v)}/>
      if form is Failed {
        <p @err role="alert">"Payment failed. Check your details and try again."</p>
      }
      <button @pay type="submit" aria-disabled={form is Submitting}>
        "Pay " {showMoney(amount)}
      </button>
    </form>
}
-- ACCEPTED. Double submit: Submitting has no Submit transition, so the event is dropped (D2);
--   the generated Playwright scenario "Submitting ignores Submit" asserts it (regression A-09).
-- PII: "checkout_contact" has a pii field; the one Cap[Consent] in scope (prop consent) is passed.
-- Guards: the transitions into Submitting are guarded, and each is followed by one without a guard, so Submit always has
--   an effect in Editing and Failed. All five states are graph-reachable.
-- NOTE UI-616: Submitting drops EditEmail, SetGift and Submit. That is meant: the order is on its way.
-- R2: the mark of the checkbox is fg on bg. The error text is referred to by aria-describedby, which is left out while
--   the text is not there (2.7).
-- REJECTED: removing the prop `consent`                          -> UI-804
-- REJECTED: emitting "checkout_submitted" without `amount`       -> UI-802
-- REJECTED: guard `when do Clock.now () > 0`                     -> UI-604 (guard not pure)
-- REJECTED: `fallback ... fail_open` for amount                  -> UI-902 (Money is security-tagged)
-- REJECTED: `do Telemetry.log { ... }` in place of an `emit`      -> UI-408
-- WARNING:  `Editing -Submit-> Editing` written before the guarded one -> UI-611 (then the order can never be sent)
-- REJECTED: the email <input> without onInput                    -> UI-103
-- REJECTED: the checkbox without onToggle                        -> UI-103 (a checkbox is controlled by checked and onToggle)
-- REJECTED: removing the <label> of the email field              -> UI-719
-- REJECTED: putting that <label> inside `if form is Editing { }`  -> UI-719 (in Failed the field is rendered without it)
-- ACCEPTED: the opposite, the checkbox inside `if form is Editing { }` with its <label> outside. The label is rendered
--   wherever the checkbox is (R8); in the other states it is rendered without its `for` (2.7). WARNING UI-617: the checkbox may go with the focus on it.
```

## E.4 Listbox: ARIA context through a component boundary

```
component Choice {
  props {
    label    : NonEmptyStr,
    selected : Bool,
    onPick   : (Unit -w-> Unit ! <sig.write>)
  }
  style {
    @opt { ink: fg  text: body  focus: accent  size: hit hit  pad: s2
           on selected { surface: track  border: edge }
           on hover { surface: panelHover } }
  }
  render =>
    <div @opt role="option" aria-selected={selected} tabindex="-1"
         onClick={onPick}
         onKeyDown={fn(k: Str) => if k = "Enter" || k = " " then onPick () else ()}>
      {label}
    </div>
}
-- Inferred signature of Choice:
--   requires surface in { bg, panel, panelHover, onAccent, track }   (fg text 4.5 and accent focus 3.0)
--   requires context in { listbox, group in listbox }                (R5 for role option)
--   provides roots { option }   provides interactive

component FruitPicker {
  props { }
  signal picked : Str = "apple"
  style {
    @cap { ink: fg  text: body }
    @box { surface: panel  border: edge  focus: accent  pad: s1  layout: column }
  }
  render =>
    <div>
      <span @cap>"Favourite fruit"</span>
      <div @box role="listbox" aria-labelledby={@cap} tabindex="0"
           onKeyDown={fn(k: Str) =>
             if k = "ArrowDown" then do Dom.focusItem (@box, Next)
             else if k = "ArrowUp" then do Dom.focusItem (@box, Previous)
             else if k = "Home" then do Dom.focusItem (@box, First)
             else if k = "End" then do Dom.focusItem (@box, Last)
             else ()}>
        <Choice label="Apple"  selected={read picked = "apple"}
                onPick={fn(u: Unit) => picked := "apple"}/>
        <Choice label="Banana" selected={read picked = "banana"}
                onPick={fn(u: Unit) => picked := "banana"}/>
        <Choice label="Cherry" selected={read picked = "cherry"}
                onPick={fn(u: Unit) => picked := "cherry"}/>
      </div>
    </div>
}
-- ACCEPTED. At each call the context is (surface panel, role parent listbox): admitted by Choice.
--   R6: listbox owns options (the roots Choice provides). R7: listbox named through @cap.
-- Keyboard: Tab reaches the listbox, the arrows, Home and End move among the options, which belong to another component
--   (focusItem, 2.7), and Enter or Space picks one. A key pressed on an option reaches its own handler and then the listbox's.
-- States: selected and hover together give panelHover, since hover comes later (5.2): fg on it is 14.03 / 9.49.
-- REJECTED: a <Choice .../> placed beside the <span>, outside the listbox -> UI-712
-- REJECTED: @box { surface: accent ... }                                   -> UI-711 (fg on accent is 3.39 in Light, 2.02 in Dark)
-- REJECTED: removing tabindex from @opt                                    -> UI-716
-- REJECTED: removing tabindex and onKeyDown from @box                       -> UI-716 (nothing in the listbox is a tab stop)
-- REJECTED: a Choice in <div role="group" aria-label="Fruit"> with no listbox around it -> UI-712 (plain group is not admitted)
-- REJECTED: a <button> beside the Choices, inside the listbox                -> UI-717
-- REJECTED: `on selected { surface: accent  ink: onAccent }` in @opt         -> UI-703: with hover as well, onAccent on
--   panelHover is 1.23 in Light and 1.76 in Dark. The hover variant must set the ink too.
-- WARNING:  the listbox handler `if k = "Home" then picked := "apple" else ()`, as in 3.2 -> UI-731: a person with a keyboard
--   can choose nothing but the apple
-- REJECTED: wrapping a Choice in <button>                                  -> UI-713
-- REJECTED: removing aria-labelledby                                       -> UI-706
-- REJECTED: putting <span @cap> inside `if read picked = "apple" { }`      -> UI-706 (the listbox is also rendered without
--   it, so the reference does not count as a name; C.6)
-- ACCEPTED: Choice with `onPick : (Unit -w-> Unit ! <fsm.send>)`, in a FruitPicker that keeps the choice in a machine
--   and passes closures such as `fn(u: Unit) => send pick.ChooseApple`. An effect label may be made of reserved words (A.1).
-- REJECTED: with `signal a : Int = 1`, `signal b : Int = 1` and the handler
--   fn(u: Unit) => a := if read picked = "apple" then 1 else 2; b := 3
--   -> E-401: the `if` extends to the right (A.6), so its else branch is `2; b := 3`, of type Unit where Int is expected.
--   `a := (if read picked = "apple" then 1 else 2); b := 3` is two writes, and is accepted.
```

## E.5 Theme pair: every pair in both themes

```
component Note {
  props { message : NonEmptyStr }
  style {
    @note { surface: panel  ink: fg  text: body  pad: s3  layout: column  gap: s1 }
    @fine { ink: fg  text: small }
  }
  render =>
    <div @note>
      <p>{message}</p>
      <p @fine>"Terms apply."</p>
    </div>
}
-- ACCEPTED in Light and Dark: fg on panel is 15.79 and 13.34.
-- REJECTED: @fine { ink: hint  text: small } -> UI-703, naming the theme:
--   "theme Dark: hint on panel is 1.91, needs 4.50 (normal text)". The same rule passes in Light (4.51);
--   compilation fails because one theme fails.
-- REJECTED: adding `hint: #66708580` to a theme        -> UI-701
-- REJECTED: omitting `hint` from theme Dark only       -> UI-720
-- REJECTED: <p class="fine">                           -> UI-721
```

## E.6 Subscription lifecycle: affine SubToken

```
component PriceTicker {
  props { symbol : NonEmptyStr, feed : Url }
  signal price : Option Int = None
  mount =>
    do Fetch.subscribe (feed, fn(msg: Str) => price := decode[Int](msg))
  unmount (tok) => do Fetch.unsubscribe tok
  style { @line { ink: fg  text: body } }
  render =>
    <p @line>
      {symbol} ": "
      match read price { | Some(p) => { {p} } | None => { "no price now" } }
    </p>
}
-- ACCEPTED. The mount result has type SubToken, an affine type, so `tok` has multiplicity 1 with nothing written.
--   The runtime carries it between mount and unmount wrapped in Held (B.3). A message that cannot be read, and the time
--   before the first one, are shown as what they are and not as a price.
-- REJECTED: unmount (tok) => do Fetch.unsubscribe tok; do Fetch.unsubscribe tok  -> UI-301
-- WARNING:  unmount (tok) => ()                                                  -> UI-302 (token dropped)
-- REJECTED: signal last : SubToken = ...                                         -> UI-304
-- REJECTED: mount => 42                                                           -> UI-305
-- REJECTED: mount => let t = do Fetch.subscribe (feed, fn(m: Str) => ()) in let stop = fn(u: Unit) => do Fetch.unsubscribe t in stop ()
--                                                                                  -> UI-306 (a function value captures t)
-- WARNING:  with `price : Int = 0`, `match decode[Int](msg) with | Some(p) => price := p | None => () end` -> UI-906
-- REJECTED: signal wrong : Signal Int = ..., and {sigRead(x)}                      -> UI-408 (names of the elaborator)
```

## E.7 Static cycle rejected

```
component Cyclic {
  props { useB : Bool }
  signal base : Int = 1
  derive a : Int = if useB then read b else 0
  derive b : Int = read a + read base
  style { @out { ink: fg  text: body } }
  render => <p @out>{read b}</p>
}
-- REJECTED: UI-402, cycle a -> b -> a. reads(a) = { b } by branch union, although a reads b only
--   when useB holds. Hint printed with the diagnostic: split the conditional, e.g.
--     derive b : Int = read base
--     derive a : Int = if useB then read b else 0
-- REJECTED: derive a : Int = (base := 2; 0)             -> UI-403 (a derive body may not write)
-- REJECTED: signal copy : Int = base                  -> UI-404 (a signal name is not a value)
-- REJECTED: with `signal f : (Unit -w-> Int ! <sig.read>) = fn(u: Unit) => 0` and
--   `def apply(g: (Unit -w-> Int ! <sig.read>)) : Int ! <sig.read> = g(())`, the declaration
--   derive d : Int = apply(read f) + 1                 -> UI-407: a handler could write `f := fn(u: Unit) => read d`
```

## E.8 Keyed list with resource loading states

```
alias Article = { id : Int, title : Str }

def listRequest(source: Url) : Request =
  { method = "GET", url = source, headers = Nil, body = "" }

component ArticleRow {
  props { title : Str }
  style { @item { ink: fg  text: body  pad: s2 } }
  render => <span @item>{title}</span>
}

component ArticleList {
  props { source : Url }
  signal items : List Article = Nil
  machine res : Resource
  on res enter Loading =>
    do Dom.restoreFocus (@wait);
    let r = do Fetch.request (listRequest(source)) in
    if r.status != 200 then send res.Reject("the server answered with an error")
    else match decode[List Article](r.body) with
         | Some(xs) => items := xs; send res.Resolve(r.body)
         | None => send res.Reject("the answer could not be read")
         end
  on res enter Failed => do Dom.restoreFocus (@retry)
  on res enter Ready => do Dom.restoreFocus (@list)
  mount => send res.Load
  unmount (u) => ()
  style {
    @panel { surface: panel  pad: s3  layout: column  gap: s2 }
    @msg   { ink: fg  text: body }
    @wait  { ink: fg  text: body  focus: accent }
    @retry { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
    @list  { layout: column  gap: s1  focus: accent }
  }
  render when res in Idle =>
    <div @panel><p @msg>"Nothing loaded yet."</p></div>
  render when res in Loading =>
    <div @panel><p @wait role="status" tabindex="-1">"Loading articles."</p></div>
  render when res in Failed =>
    <div @panel role="alert">
      <p @msg>"Could not load the articles: " {res.ctx.error} "."</p>
      <button @retry onClick={send res.Load}>"Retry"</button>
    </div>
  render when res in Ready =>
    <div @panel>
      <ul @list tabindex="-1">
        for a in read items key a.id {
          <li><ArticleRow title={a.title}/></li>
        }
      </ul>
    </div>
}
-- ACCEPTED. Shape of the Ready clause: El(div, El(ul, Rep(El(li, Call(ArticleRow))))).
--   R6: the list's role-children are list items. Every state of Resource has a clause (U4), and each its own (no UI-615).
-- An answer that cannot be read is a failure, decided in the reaction before it answers, and not an empty list.
-- If the component is unmounted, or Loading is left, while the request is pending, the answer is ignored (2.7).
-- Focus: Retry disappears when it is pressed; the focus goes to the message, and from there to what replaces it.
-- REJECTED: `for a in ... { ... }` without `key`        -> UI-102
-- REJECTED: removing the Failed clause                  -> UI-602
-- REJECTED: <ul> containing <ArticleRow> directly       -> UI-717
-- REJECTED: <ul> with a <div> around the items            -> UI-717 (C.4: only li, calls and the slot)
-- REJECTED: `for a in (send res.Load; read items) key a.id { ... }` -> UI-405 (render expressions may not send)
-- WARNING:  the reaction answering Resolve(r.body) always, and `match decode[List Article](res.ctx.body) with
--   | Some(xs) => xs | None => Nil end` as the source of the list, as in 3.2 -> UI-906
-- WARNING:  removing the reaction on Failed or on Ready   -> UI-617
-- NOTE:     the single clause `render => <p @msg>{res.ctx.body}</p>` in place of the four, without the reactions that move the
--   focus -> UI-615, for all four states
```

## E.9 Extern component and host boundary guard

```
extern component DatePicker from "@acme/datepicker" {
  props {
    value    : Str,
    label    : NonEmptyStr,
    onChange : (Str -w-> Unit ! <sig.write>)
  }
  a11y {
    requires surface in { bg, panel }
    provides roots { group }
    provides interactive
  }
}

export component Booking {
  props {
    seats : {x: Int | 1 <= x && x <= 8},
    title : NonEmptyStr
  }
  signal date : Str = ""
  style {
    @card  { surface: panel  pad: s3  layout: column  gap: s2 }
    @title { ink: fg  text: head }
    @info  { ink: fg  text: body }
    @err   { ink: danger  text: body }
  }
  degradation {
    on refinement_failure(seats) => fallback value (if it < 1 then 1 else 8) fail_open
    on refinement_failure(title) => fallback render
        <p @err role="alert">"Booking is unavailable."</p> fail_closed
  }
  render =>
    <section @card aria-label={title}>
      <h2 @title>{title}</h2>
      <p @info>"Seats: " {seats}</p>
      <DatePicker value={read date} label="Travel date"
                  onChange={fn(d: Str) => date := d}/>
    </section>
}
-- ACCEPTED, when aura.json allows the extern component "@acme/datepicker" and fail_open for Booking.seats (2.5).
-- Host boundary: the generated wrapper guards seats (integer in 1..8) and title (non-empty);
--   a host passing seats = 150 gets 8 and an aura.degradation event, never an exception (Theorem 6.1).
-- WARNING UI-906: the person who asked for 150 seats sees 8 and is not told. It is here to show `fallback value`; a real
--   page would use the render form, as `title` does.
-- Inferred signature of Booking: requires surface in { bg, panel, panelHover, onAccent }
--   (the fallback text is danger on the host's surface); requires heading >= 1 (it starts at h2).
--   Both are printed in the compliance report as obligations of the host page (A-6).
-- Compliance report lists DatePicker from "@acme/datepicker" under "trusted, not checked" (A-7).
-- REJECTED: either of the two missing from aura.json                      -> UI-191
-- REJECTED: extern component without the a11y block                      -> UI-106
-- REJECTED: adding the prop `parts : List {d: Int | d != 0}` without a clause -> UI-901 (a refinement inside a list is guarded too)
-- REJECTED: a prop `range : (Int, Int)` in DatePicker                    -> UI-905 (B.3)
-- REJECTED: @card { surface: accent ... }                                -> UI-711 (DatePicker admits bg, panel)
-- REJECTED: removing the seats clause                                    -> UI-901 (exported, refined prop)
-- REJECTED: adding the prop `signal chosen : write Str` to Booking       -> UI-905
```

## E.10 Parallel composition with dead state pairs

```
fsm Dialog {
  states { Closed, Opened }
  events { Open, Close }
  transitions {
    Closed -Open->  Opened
    Opened -Close-> Closed
  }
}

fsm Loader {
  states { Idle, Busy, Loaded }
  events { Open, Finish, Close }
  transitions {
    Idle   -Open->   Busy
    Busy   -Finish-> Loaded
    Busy   -Close->  Idle
    Loaded -Close->  Idle
  }
}

fsm DetailsDialog = Dialog || Loader sync { Open, Close }

component Details {
  props { summary : NonEmptyStr }
  machine d : DetailsDialog
  on d enter (Opened, Busy) =>
    do Dom.focus (@close);
    send d.Finish                                     -- stands in for a fetch (see E.8)
  on d enter (Closed, _) => do Dom.focus (@open)
  style {
    @open  { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
    @sheet { surface: panel  border: edge  pad: s3  layout: column  gap: s2  layer: overlay }
    @txt   { ink: fg  text: body }
    @close { surface: bg  ink: fg  text: body  border: edge  focus: accent  size: hit hit  pad: s2 }
  }
  render when d in (Closed, _) =>
    <div>
      <button @open onClick={send d.Open}>"Show details"</button>
    </div>
  render when d in (Opened, Busy) =>
    <div @sheet role="dialog" aria-label="Details">
      <p @txt role="status">"Loading details."</p>
      <button @close onClick={send d.Close}>"Close"</button>
    </div>
  render when d in (Opened, Loaded) =>
    <div @sheet role="dialog" aria-label="Details">
      <p @txt>{summary}</p>
      <button @close onClick={send d.Close}>"Close"</button>
    </div>
}
-- ACCEPTED. Reached pairs: (Closed, Idle), (Opened, Busy), (Opened, Loaded).
--   Dead pairs (note UI-610): (Closed, Busy), (Closed, Loaded), (Opened, Idle).
--   The pattern (Closed, _) is fine: it matches the reached pair (Closed, Idle).
-- Focus: opening the dialog moves the focus to its Close button, and closing it moves the focus back to the button that
--   opened it. Both reactions run after the render of the state they react to (2.7), so the node is there. The machine
--   does not enter its initial state, so nothing takes the focus when the page loads.
-- Between Busy and Loaded the Close button keeps its label, so it keeps the focus (2.7).
-- Both machines have a state or an event of the same name as others in this document; their constructors carry the name of
--   the machine, so nothing clashes (B.3). The match on the state gets a last arm for the dead pairs.
-- What the page behind the dialog does is not decided here: see the known gaps in Part IX.
-- REJECTED: adding `render when d in (Closed, Loaded) => ...`           -> UI-601, listing (Closed, Loaded)
-- REJECTED: `sync { Open }` only (Close is declared in both machines)   -> UI-609
-- REJECTED: `sync { Open, Close, Finish }`                              -> UI-608 (Finish is not declared in Dialog)
-- REJECTED: removing the (Opened, Busy) clause                          -> UI-602
```

## E.11 Responsive layout: geometry varies with the viewport, verdicts do not

```
breakpoints { compact: 600px }

component Toolbar {
  props {
    title      : NonEmptyStr,
    onContinue : (Unit -w-> Unit ! <fsm.send>)
  }
  style {
    @bar   { surface: panel  pad: s3  layout: row  gap: s3
             on compact { layout: column  gap: s1  pad: s2 } }
    @title { ink: fg  text: head }
    @go    { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
  }
  render =>
    <div @bar>
      <h2 @title>{title}</h2>
      <button @go onClick={onContinue}>"Continue"</button>
    </div>
}
-- ACCEPTED. Below 600px the bar stacks its children. No rule of AURA-A11Y reads layout, pad or gap,
--   so every verdict is the same in both regimes (5.2). The emitted CSS has one media query, for @bar.
--   The stories carry two viewports, and the axe scan runs at both.
-- REJECTED: on compact { text: small }                      -> UI-725 (a breakpoint variant sets only layout, pad, gap)
-- REJECTED: on compact { size: s1 s1 }                      -> UI-725
-- REJECTED: on tablet { layout: column }                    -> UI-725 (undeclared breakpoint)
-- REJECTED: breakpoints { compact: 600px  wide: 400px }     -> UI-726 (bounds must increase)
-- WARNING:  onClick={()}, as in 3.2                         -> UI-727 (the button does nothing)
```

## E.12 Accepted, and wrong: the register

A verdict says that the rules hold. This register lists programs that hold every rule and still fail somebody, so that the limits of a verdict are written down in the same place as the examples. It is AURA's form of the list of misleading contracts that Rattle keeps, and of VERAI's 1.7. **An entry is never removed.** When a rule or a warning closes a case, its last column changes. A case found later is added here first, with its program, who is harmed, and why the checker says nothing (I.2, attack rounds).

The entries were found by hand in the review of December 2026. H-01 to H-07 were written as programs and parsed; the first three and H-20 to H-24 were also opened in a browser.

| # | The program | Who is harmed, and how | In 3.3 |
|---|---|---|---|
| H-01 | `<button aria-label=" ">` | a screen reader says "button" and nothing else | UI-706 |
| H-02 | `<button tabindex="-1">"Save"</button>` | a person without a pointer never reaches it | UI-716 |
| H-03 | `<div aria-hidden={true}><button>...` | Tab reaches a control that is not announced | UI-730 |
| H-04 | a component on Resource with one clause | a failure looks like an empty answer | note UI-615 |
| H-05 | `for r in rows key r.id { <button>"Delete"</button> }` | a list of controls all called "Delete" | warning UI-728 |
| H-06 | a dialog opened, closed and opened again while a request is pending | the answer to the first request is shown as that of the second | cannot happen when a reaction starts the request, as in E.8 (2.7); **accepted** when an event handler does, because its request belongs to no state |
| H-07 | `role="button"` with `onKeyDown={fn(k: Str) => ()}` | the key does nothing | warning UI-727 |
| H-08 | a listbox whose options are all "-1" and whose keys move no focus | only a pointer can choose | warning UI-731 |
| H-09 | `onClick={()}` | the button does nothing | warning UI-727 |
| H-10 | a guard refuses an event and no transition follows | the person presses, and nothing happens or is said | note UI-616 |
| H-11 | `None => Nil` after `decode` | an unreadable answer is shown as "no results" | warning UI-906 |
| H-12 | a clamp: 150 shown as 100, or 8 | the person believes a value that nobody supplied | UI-902 in ARIA and names; else warning UI-906 |
| H-13 | the control with the focus disappears | the keyboard starts again at the top of the page | warning UI-617 |
| H-14 | "x" on the button, "Dismiss" in the name | speaking what is visible does not work | warning UI-729 |
| H-15 | a machine without the state that the task needs: no Failed, no Blocked | whoever meets that case | **accepted.** The rules compare the machine with its rendering, never with the task. A person reads the machine (1.7) |
| H-16 | a button called "Button 1"; a heading that says nothing | anyone who navigates by names | **accepted.** Content quality (1.5) |
| H-17 | `extern style` where a colour failed | whoever could not read that colour | UI-191 unless the project allows it, and then a line in part 1 of the report |
| H-18 | the host puts the component on a surface that it does not admit | the same | in the report; a development build warns (2.5) |
| H-19 | a control in a state that ends by itself after 4 seconds | whoever needs more time | **accepted**; a line in part 1 of the report |
| H-20 | hover and focus variants that fail only together (E.2, last variants) | text at 4.01 where 4.5 is needed | UI-703 |
| H-21 | a link without ink in a coloured banner | the browser's blue on it, at 1.83 | painted in the resolved ink (Part VIII) |
| H-22 | two labels in a `for`, each `for={@f}` | the first field is called "Ana Luis", the second has no name | each item has its own `@f` (2.6) |
| H-23 | `<label for={@s}>` on a `div` with role checkbox | no name | UI-719 |
| H-24 | `<button role="none">` | a button without a name | UI-718 |
| H-25 | a state told only by the colour of `on selected` | whoever does not see that colour | **accepted**; for human audit (5.7) |
| H-26 | an overlay with role dialog, and Tab goes on behind it | whoever navigates with the keyboard | **accepted**; Part IX |
| H-27 | `role="status"` on a node that appears with its text | some screen readers say nothing | **accepted**; Part IX, to be tried with screen readers before a rule is written |
| H-28 | a composite machine; a reaction on `(Paying, _)` waits for an answer, and the other component makes a step | the step enters the pattern again, so the reaction starts afresh and the payment is requested twice | **accepted** (issue #73). Two machines bound apart in the component do not do this |
