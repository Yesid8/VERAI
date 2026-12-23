# AURA syntax pilot (Stage P, AURA 3.2 Annex I.2)

Ten components written in AURA by a model that had only the reference text, to learn where the syntax
trips it before a parser is built. The report is D-014 in DECISIONS.md (regression R-19). The pilot is
not a measurement and has no threshold.

`NN.aura` is the **first attempt** at description NN, exactly as the model wrote it. A file that does
not parse is a result: never correct it.

## Procedure

- One new agent per description, with no memory of this project's work and no contact with the others.
- What each agent was told to read, and nothing else: the README of AURA 3.2, its Appendix A and its
  Appendix E (docs/spec/aura-3.2/README.md, 05-grammar-and-elaboration.md up to Appendix B, and
  07-examples.md, copied to a directory outside the repository). It got neither Appendix B nor
  VERAI's grammar, which Appendix A inherits.
- Each agent wrote its file once. It was told not to run anything, not to check the result, and not
  to change it.
- The descriptions and the prompt below were committed before any agent ran. No description is an
  example of Appendix E, and none names an AURA construct.
- Each file then went through the recogniser:
  `python3 docs/spec/aura-3.2/tools/grammar_check.py docs/spec/aura-3.2 pilot/NN.aura`

AURA 3.2 is now in docs/spec/archive/aura-3.2/. The ten files still parse with the grammar of 3.3.

## Result

9 of 10 parse. 01 fails at `<fsm.send>`, an effect label that A.1 lists and its own production cannot
generate. See D-014 for the classification, the doubts that recur and the proposals.

That was the grammar of the day. With the changes of D-015, the ten files parse as they were written.

Claude Code also loaded this repository's CLAUDE.md into each agent's context; it shows no AURA syntax.

## Prompt

The same for every agent, with the description in place of DESCRIPTION and the number in place of NN:

> You are going to write one user-interface component in AURA, a language you have not seen before.
>
> Read these three files, completely, before you write. They are your only reference:
> - REFERENCE/README.md (what AURA is)
> - REFERENCE/appendix-a.md (the grammar)
> - REFERENCE/appendix-e.md (example programs)
>
> Do not open, search or list any other file or directory, and do not use the web. The references
> mention other files that you do not have; do the best you can without them.
>
> The component:
>
> DESCRIPTION
>
> Write a complete AURA program for it, with every declaration the component needs. You can use the
> themes of section E.0 without repeating them, unless the description asks for its own colours. Put
> only AURA code in the file; comments are allowed.
>
> Write it once, to OUTPUT/NN.aura, with the Write tool. This exercise records first attempts: do not
> run or check the file with any tool, and do not edit or rewrite it afterwards. If something is
> unclear, decide and go on.
>
> When it is written, answer with one short list: the places where you were unsure of the syntax, and
> what you decided in each.

## Descriptions

| NN | Component | Covers |
|---|---|---|
| 01 | Frequently asked questions | state, accessibility |
| 02 | Product search | state, lists |
| 03 | Settings switches | accessibility, reuse |
| 04 | Delete a project | dialog, state machine, network |
| 05 | Sign-up in two steps | form, state machine, validation |
| 06 | Session about to expire | timed state machine, dialog |
| 07 | To-do list | lists, state |
| 08 | Pricing plans | responsive layout, own colours |
| 09 | Tabs | accessibility, keyboard |
| 10 | Audio player | two independent state machines, bounded number |

**01. Frequently asked questions.** An accordion with three questions about a shop: delivery times,
returns, and payment methods. Each question is a heading with a button; pressing it shows its answer
below, and pressing it again hides it. At most one answer is visible at a time, so opening one closes
the other. When the page loads, the first answer is open. A screen reader has to be able to tell which
questions are open and which answer belongs to each question.

**02. Product search.** A search field above a list of products. The page that uses the component gives
it the products, each with an identifier, a name and a price in whole euros. As the person types, the
list shows only the products whose name contains the text. Above the list there is a line with the
number of results, which a screen reader announces when it changes. If nothing matches, a message says
so in place of the list. A button clears the search and appears only when there is text in the field.

**03. Settings switches.** A labelled on/off switch, and a settings panel that uses three of them: email
notifications, weekly summary, and dark sidebar. The switch receives its label, whether it is on, and
what to do when the person changes it. It works with the mouse and with the space key, and a screen
reader announces it as a switch with its state. The panel remembers the three settings and has a button
that puts them all back to off.

**04. Delete a project.** A button "Delete project" that opens a confirmation dialog. The dialog has a
title, a sentence that names the project, and two buttons, "Cancel" and "Delete". While the request to
the server is running, the dialog says "Deleting" and the Delete button cannot be pressed again. If the
server answers with an error, the dialog stays open, shows an error message and lets the person try
again. If it works, the dialog closes and a message says that the project was deleted. Escape cancels,
except while the request is running.

**05. Sign-up in two steps.** A form in two steps. The first step asks for a name and an email address,
and the button "Next" goes on only if the name is not empty and the address contains an "@". The second
step shows a summary of what was typed, a checkbox to accept the terms, and the buttons "Back" and
"Create account". The account can be created only with the terms accepted. "Back" keeps what was typed.
After sending, the component shows that it is working, and then a welcome message with the person's name
or an error with a button to try again. Each field has a visible label and, when it is wrong, a message
that a screen reader connects to the field.

**06. Session about to expire.** A component that watches a session. After ten minutes without
activity it shows a warning, "Your session is about to end", with a button "Stay signed in". If the
person presses the button, the ten minutes start again. If one more minute goes by, the session ends,
and the component shows "You have been signed out" with a link to the sign-in page. While the session is
active the component shows only a small text, "Signed in as" and the person's name.

**07. To-do list.** A list of tasks. The person can add a task by typing it and pressing a button, mark
a task as done with a checkbox, and delete a task with a button next to it. Three buttons choose what is
shown: all the tasks, only the pending ones, or only the ones done; the one in use is marked. Below the
list a line says how many tasks are pending. An empty task cannot be added, and after adding one the
field is empty again.

**08. Pricing plans.** A section with three plans, Basic, Team and Company. Each plan has a name, a
monthly price, a list of what it includes, and a button to choose it. The plan in the middle is marked
as recommended and stands out by its colours. On wide screens the three plans are side by side; on
medium screens the space between and inside them is smaller; on phones they are one below the other.
The component defines its own colours and text sizes, for a light and a dark appearance.

**09. Tabs.** A product page section with three tabs: description, specifications and reviews. Only the
content of the selected tab is shown. A tab is selected with a click or with the keyboard: the left and
right arrows move to the previous and next tab, going around at the ends, and Home and End go to the
first and the last. Only the selected tab is reached with the Tab key. A screen reader announces the
tabs, which one is selected, and which panel each one controls.

**10. Audio player.** A small player for one song. Playback can be stopped, playing or paused, with
buttons for play, pause and stop, and only the buttons that make sense in each situation. Independently
of that, the sound can be on or muted, with a button that changes it: stopping the song does not change
whether it is muted. The page gives the title of the song and an initial volume from 0 to 100; if the
page gives a number outside that range, the component uses the nearest end of the range. Two buttons
turn the volume up and down by ten, without leaving the range. The component shows the title, the state
of playback, and the volume or the word "muted".
