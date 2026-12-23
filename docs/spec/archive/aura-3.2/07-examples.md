> AURA 3.2 specification --- file 8 of 10. Index, reading order and cross-reference key: [README.md](README.md).

# APPENDIX E: EXAMPLE PROGRAMS (ACCEPTANCE SET)

Eleven complete programs in the 3.2 grammar. They are executable acceptance criteria, not illustrations: each must parse with Appendix A, be accepted or rejected exactly as its comments say, and build its stories and tests. E.2, E.4, E.5, E.8, E.10 and E.11 are in the S-profile and must build at the S-gate; all eleven must build at E-M1.

What has been checked mechanically: every program below, and the prelude extension of B.1 and B.2, was parsed by a recogniser written directly from Appendix A of this specification and Appendix A of VERAI 5.1 (`tools/grammar_check.py`). That check found the two grammar defects of finding R-24. What has not: no verdict --- accepted, rejected, the code, the inferred signature --- was produced by a tool, because no checker exists yet. The contrast ratios were computed; everything else was derived by hand. Lines beginning `-- REJECTED:` describe the variant that must fail and the code it must fail with; each such variant is a separate golden test.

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

## E.1 Progress: refined prop, both degradation forms

```
component Progress {
  props {
    progress  : Percentage,
    ariaLabel : NonEmptyStr
  }
  style {
    @track   { surface: track  border: edge  size: barw barh }
    @fill    { surface: accent }
    @unknown { ink: fg  text: body }
  }
  degradation {
    on refinement_failure(progress)  => fallback value (if it < 0 then 0 else 100) fail_open
    on refinement_failure(ariaLabel) => fallback render
        <p @unknown role="status">"Progress unavailable"</p> fail_closed
  }
  render =>
    <div @track role="progressbar" aria-label={ariaLabel}
         aria-valuemin={0} aria-valuemax={100} aria-valuenow={progress}>
      <div @fill/>
    </div>
}
-- ACCEPTED. R2: fill accent on track 3.47 / 4.68. R7: progressbar named by a NonEmptyStr.
-- Inferred signature: requires surface in { bg, panel, panelHover, onAccent, track }
--   (the fallback text is fg on the context surface); provides roots { progressbar, status }.
-- REJECTED: fail_open on ariaLabel                      -> UI-902 (NonEmptyStr is a11y-tagged)
-- REJECTED: `fallback value "n/a" fail_closed`          -> UI-904 (fail_closed needs the render form)
-- REJECTED: removing the ariaLabel clause, with a caller passing a Str -> UI-901
-- REJECTED: aria-label={"" }                            -> UI-706 (not provably non-empty)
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
    <div @box role="status">
      {message}
      <button @close aria-label="Dismiss" onClick={send life.Dismiss}>"x"</button>
    </div>
}
-- ACCEPTED. Theorem 4.4: min after-literal <= bound in Entering (180), Visible (4000), Leaving (220).
-- Stories: 4 (one per state). Playwright: 5 transitions, 3 of them timed.
-- REJECTED: `Visible -after(5000ms)-> Leaving` as the only exit of Visible -> UI-605
-- REJECTED: dropping `{ reset c }` on `Hidden -Show-> Entering`            -> UI-612
-- REJECTED: removing the second render clause                              -> UI-602 (Entering, Visible, Leaving)
-- REJECTED: removing `surface` from @box (an overlay node)                -> UI-702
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
  states { Editing, Submitting, Done, Failed }
  events { EditEmail(Str), SetGift(Bool), Submit, Resolve, Reject }
  context { email : Str = "", gift : Bool = false, attempts : Int = 0 }
  transitions {
    Editing    -EditEmail(v)-> Editing    { set email = v }
    Editing    -SetGift(v)->   Editing    { set gift = v }
    Editing    -Submit->       Submitting when validEmail(email) { set attempts = attempts + 1 }
    Submitting -Resolve->      Done
    Submitting -Reject->       Failed
    Failed     -EditEmail(v)-> Editing    { set email = v }
    Failed     -SetGift(v)->   Editing    { set gift = v }
    Failed     -Submit->       Submitting when attempts < 3 { set attempts = attempts + 1 }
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
  style {
    @form  { surface: panel  pad: s3  layout: column  gap: s2 }
    @lbl   { ink: fg  text: body }
    @email { surface: bg  ink: fg  text: body  border: edge  focus: accent  size: barw hit  pad: s2 }
    @gift  { surface: bg  border: edge  focus: accent  size: hit hit }
    @err   { ink: danger  text: body }
    @pay   { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2
             on disabled { surface: track  ink: fg } }
    @done  { ink: fg  text: body }
  }
  degradation {
    on refinement_failure(amount) => fallback render
        <p @err role="alert">"The order total is unavailable."</p> fail_closed
  }
  render when form in Done =>
    <p @done role="status">"Order placed. Thank you."</p>
  render when form in _ =>
    <form @form aria-label="Checkout" onSubmit={send form.Submit}>
      <label @lbl for={@email}>"Email address"</label>
      <input @email type="email" value={form.ctx.email}
             onInput={fn(v: Str) => send form.EditEmail(v)}/>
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
-- Guards: the transitions into Submitting are guarded; all four states are graph-reachable.
-- REJECTED: removing the prop `consent`                          -> UI-804
-- REJECTED: emitting "checkout_submitted" without `amount`       -> UI-802
-- REJECTED: guard `when do Clock.now () > 0`                     -> UI-604 (guard not pure)
-- REJECTED: `fallback ... fail_open` for amount                  -> UI-902 (Money is security-tagged)
-- REJECTED: the email <input> without onInput                    -> UI-103
-- REJECTED: the checkbox without onToggle                        -> UI-103 (a checkbox is controlled by checked and onToggle)
-- REJECTED: removing the <label> of the email field              -> UI-719
-- REJECTED: putting that <label> inside `if form is Editing { }`  -> UI-719 (in Failed the field is rendered without it)
-- ACCEPTED: the opposite, the checkbox inside `if form is Editing { }` with its <label> outside. The label is rendered
--   wherever the checkbox is (R8); in the other states it is rendered without its `for` (2.7).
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
           on hover { surface: panelHover } }
  }
  render =>
    <div @opt role="option" aria-selected={selected} tabindex="-1"
         onClick={onPick}
         onKeyDown={fn(k: Str) => if k = "Enter" then onPick () else ()}>
      {label}
    </div>
}
-- Inferred signature of Choice:
--   requires surface in { bg, panel, panelHover, onAccent, track }   (fg text 4.5 and accent focus 3.0)
--   requires context in { listbox, group }                           (R5 for role option)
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
           onKeyDown={fn(k: Str) => if k = "Home" then picked := "apple" else ()}>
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
-- REJECTED: a <Choice .../> placed beside the <span>, outside the listbox -> UI-712
-- REJECTED: @box { surface: accent ... }                                   -> UI-711 (fg on accent is 3.39 in Light, 2.02 in Dark)
-- REJECTED: removing tabindex from @opt                                    -> UI-716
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
  signal price : Int = 0
  mount =>
    do Fetch.subscribe (feed, fn(msg: Str) =>
      match decode[Int](msg) with | Some(p) => price := p | None => () end)
  unmount (tok) => do Fetch.unsubscribe tok
  style { @line { ink: fg  text: body } }
  render => <p @line>{symbol} ": " {read price}</p>
}
-- ACCEPTED. The mount result has type SubToken, an affine type, so `tok` has multiplicity 1 with nothing written.
--   The runtime carries it between mount and unmount wrapped in Held (B.3).
-- REJECTED: unmount (tok) => do Fetch.unsubscribe tok; do Fetch.unsubscribe tok  -> UI-301
-- WARNING:  unmount (tok) => ()                                                  -> UI-302 (token dropped)
-- REJECTED: signal last : SubToken = ...                                         -> UI-304
-- REJECTED: mount => 42                                                           -> UI-305
-- REJECTED: an onClick handler that mentions a token bound outside it            -> UI-306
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
```

## E.8 Keyed list with resource loading states

```
alias Article = { id : Int, title : Str }

def articles(body: Str) : List Article =
  match decode[List Article](body) with | Some(xs) => xs | None => Nil end

def listRequest(source: Url) : Request =
  { method = "GET", url = source, headers = Nil, body = "" }

component ArticleRow {
  props { title : Str }
  style { @item { ink: fg  text: body  pad: s2 } }
  render => <span @item>{title}</span>
}

component ArticleList {
  props { source : Url }
  machine res : Resource
  on res enter Loading =>
    let r = do Fetch.request (listRequest(source)) in
    if r.status = 200 then send res.Resolve(r.body) else send res.Reject("HTTP error")
  mount => send res.Load
  unmount (u) => ()
  style {
    @panel { surface: panel  pad: s3  layout: column  gap: s2 }
    @msg   { ink: fg  text: body }
    @retry { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
    @list  { layout: column  gap: s1 }
  }
  render when res in Idle =>
    <div @panel><p @msg>"Nothing loaded yet."</p></div>
  render when res in Loading =>
    <div @panel><p @msg role="status">"Loading articles."</p></div>
  render when res in Failed =>
    <div @panel role="alert">
      <p @msg>"Could not load the articles."</p>
      <button @retry onClick={send res.Load}>"Retry"</button>
    </div>
  render when res in Ready =>
    <div @panel>
      <ul @list>
        for a in articles(res.ctx.body) key a.id {
          <li><ArticleRow title={a.title}/></li>
        }
      </ul>
    </div>
}
-- ACCEPTED. Shape of the Ready clause: El(div, El(ul, Rep(El(li, Call(ArticleRow))))).
--   R6: the list's role-children are list items. Every state of Resource has a clause (U4).
-- REJECTED: `for a in ... { ... }` without `key`        -> UI-102
-- REJECTED: removing the Failed clause                  -> UI-602
-- REJECTED: <ul> containing <ArticleRow> directly       -> UI-717
-- REJECTED: `for a in (send res.Load; articles(res.ctx.body)) key a.id { ... }` -> UI-405 (render expressions may not send)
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
-- ACCEPTED. Host boundary: the generated wrapper guards seats (integer in 1..8) and title (non-empty);
--   a host passing seats = 150 gets 8 and an aura.degradation event, never an exception (Theorem 6.1).
-- Inferred signature of Booking: requires surface in { bg, panel, panelHover, onAccent }
--   (the fallback text is danger on the host's surface); requires heading >= 1 (it starts at h2).
--   Both are printed in the compliance report as obligations of the host page (A-6).
-- Compliance report lists DatePicker from "@acme/datepicker" under "trusted, not checked" (A-7).
-- REJECTED: extern component without the a11y block                      -> UI-106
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
-- REJECTED: adding `render when d in (Closed, Loaded) => ...`           -> UI-601, listing (Closed, Loaded)
-- REJECTED: `sync { Open }` only (Close is declared in both machines)   -> UI-609
-- REJECTED: `sync { Open, Close, Finish }`                              -> UI-608 (Finish is not declared in Dialog)
-- REJECTED: removing the (Opened, Busy) clause                          -> UI-602
```

## E.11 Responsive layout: geometry varies with the viewport, verdicts do not

```
breakpoints { compact: 600px }

component Toolbar {
  props { title : NonEmptyStr }
  style {
    @bar   { surface: panel  pad: s3  layout: row  gap: s3
             on compact { layout: column  gap: s1  pad: s2 } }
    @title { ink: fg  text: head }
    @go    { surface: accent  ink: onAccent  text: body  focus: fg  size: hit hit  pad: s2 }
  }
  render =>
    <div @bar>
      <h2 @title>{title}</h2>
      <button @go onClick={()}>"Continue"</button>
    </div>
}
-- ACCEPTED. Below 600px the bar stacks its children. No rule of AURA-A11Y reads layout, pad or gap,
--   so every verdict is the same in both regimes (5.2). The emitted CSS has one media query, for @bar.
--   The stories carry two viewports, and the axe scan runs at both.
-- REJECTED: on compact { text: small }                      -> UI-725 (a breakpoint variant sets only layout, pad, gap)
-- REJECTED: on compact { size: s1 s1 }                      -> UI-725
-- REJECTED: on tablet { layout: column }                    -> UI-725 (undeclared breakpoint)
-- REJECTED: breakpoints { compact: 600px  wide: 400px }     -> UI-726 (bounds must increase)
```
