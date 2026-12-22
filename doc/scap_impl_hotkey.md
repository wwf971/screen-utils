<!-- The commands of Screen Capture and the keys that run them: keyboard maps in react-doc's grammar, stacked; keys of the whole system; how the settings change them. The model: scap_core.md#the-keys -->

# Commands and keys

```text
core/hotkey/default.yaml           the default keys of the app             ┐ keyboard maps, react-doc's grammar,
{workspace}/.doc-page/hotkey/main.yaml   what a person changed, over it    ┘ stacked lowest first
        │ hotkey/get: { mapList, commandList }
        ▼
the page: react-doc's own module (doc-hotkey.js) builds the table and resolves a key pressed in the window
        │                                            ──► commandRun(api)      (app/frontend/src/command.js)
        ▼
the core: the bindings "when: global" of the stack   ──► the window registers them with the system
                                                     ──► command_do(api)      (app/src-tauri/src/main.rs)
```

<a id="commands"></a>

## Commands

What a person can ask the app to do is a **command** with a name (`core/src/command.rs`: `{ api, group, title, isGlobalAllowed }`). The menus, the toolbar, the tray and the keys all run commands by their names, so a key can be given to anything a menu holds.

| who runs it | commands | |
| --- | --- | --- |
| the window (`command_do`) | `capture/region`, `capture/screen`, `capture/window`, `capture/repeat`, `record/toggle`, `record/pause`, `window/show`, `app/quit` | they act on the screen and the app as a whole, whatever program has the focus: they may be keys of the whole system (`isGlobalAllowed`) |
| the editor (`commandRun`) | `file/*`, `edit/*`, `tab/*`, `view/*`, `tool/*`, `settings/open`, `capture/editorKept`, `capture/delay` (`{ seconds }` sets the delay, none asks for it) | they act on what the editor shows; from the tray or a key of the system, the window shows the editor and hands them on (`scap:command`) |

A command that cannot be run now says why (`commandWhyNot`): the entry of a menu and the button of the toolbar are greyed out with that reason under the pointer.

## The maps

The grammar and the files are react-doc's keyboard maps (`@react-doc/main/doc_page_impl_api_hotkey.md`): a key is modifiers and one key joined by `+` (`ctrl+shift+t`; `mod` is ctrl, or cmd on macOS), a chord two strokes; a map is `hotkeyMap: { bindingList: [{ key, api, when?, params? }] }`; maps are stacked lowest first, a later binding of a key wins, and `api: null` unbinds a key of the maps below.

- **The default map** (`core/hotkey/default.yaml`, carried in the executable) is never written by the app.
- **A person's own map** is the keyboard map of the workspace doc page, where react-doc keeps a doc page's map: `.doc-page/hotkey/main.yaml`. It holds only what differs from the default: a default key given up is unbound (`{ key, api: null }`), a new key is bound. It may be edited by hand, and may include other map files (`include`).
- **`when: global`** is this app's one word in the grammar: the binding is a key of the whole system. In the window's page the name `global` is false (the system runs the key, the page does not); in a browser it is true, so the keys answer in the page being developed. The other names a binding may say: `textFocused` (something is typed in: copy, paste and undo are left to the text).

<a id="one-grammar-two-readers"></a>**One grammar, two readers.** The page reads keys with react-doc's own module (`@react-doc/hotkey`: the alias of `main/frontend/src/lib/doc-hotkey.js` of the react-doc checkout), which also stacks the maps and resolves a key: a key means here what it means in any react-doc page. The core reads them too (`core/src/hotkey.rs`): it checks what is written, and must know the keys of the system while no page is there. Both are held to one file of cases, `core/tests/fixture/hotkey-case.json` (`core/tests/hotkey_case_test.rs`, `app/frontend/tests/hotkey.test.mjs`); a key added to react-doc's grammar is added to the core and to the cases.

## Keys of the whole system

`Api::hotkey_global_list`: for every key, its topmost binding in the stack, taken when it says `when: global` and names a command; one stroke (the system knows no chord). The window registers them (`hotkey_register`, tauri-plugin-global-shortcut) at its start and after every `hotkey/set`.

**A key the system refuses is said, never dropped in silence**: another program holding the key (a screenshot tool left running) makes the registration fail; `hotkey_global_state` answers `[{ key, api, isRegistered, message }]`, the editor says it when it opens and after the keys are saved, and the row of the key in the settings says it under its field.

`hotkey/set` refuses, writing nothing: a key that does not parse, a command that is none, `when: global` on a command that acts on the editor, a chord as a key of the system.

## The settings

The tab *Keys* is the kit's table of shortcuts (`HotkeyTable`: the app gives its commands as rows, its grammar, and where a command may answer): every command with its key, a second key, and where it answers (*Everywhere* or *In the editor*, for a command that may be either). A field is pressed, then the key (`HotkeyField` of the kit; Backspace clears it); **or the key is chosen with buttons** (the keyboard button in the field, `HotkeyPick`: Ctrl, Shift, Alt, Win as toggles, then a key of the groups the grammar knows; what they make shown before it is taken), for a key whose press never reaches the page: one another program holds, or one of the app's own keys of the whole system (Alt+Q pressed in the settings takes a screenshot). What is shown is a draft: nothing is written until *Save*.

- What the stack says now is read command by command (`keyListByApi`: a key under the command of its topmost binding, in the order the maps say them).
- *Save* writes the smallest map that makes the stack say what is wanted (`ownBindingList`): a default binding no longer wanted is unbound unless a wanted binding of the same key stands over it already; a wanted binding the default does not have is bound. A key kept in the window keeps the condition the default gave its command (`!textFocused`).
- A key given to two commands marks both rows and keeps *Save* greyed out, with why.
- **The rows are searched** above the table: by what is typed, every word in a name of the command (as shown, in English, its group, its api) or the text one of its keys however it is written (`Ctrl+Shift+T`, `ctrl shift t`, and read by the grammar: `mod+d`, `cmd+d` as this machine means it: the kit's `hotkeyRowMatches` given the grammar's `keyCanonical`); or by a key pressed or chosen into the field beside it (`HotkeyField`), which keeps the commands having that key.
- *Back to the default keys* makes the draft what the default map alone says.

## The listener

`listenerMake` (`app/frontend/src/hotkey.js`), on every key pressed in the window, after the place the key happened in: a key an editor or a dialog took is never a hotkey, and no key is one while a dialog is open; a plain key (no ctrl, alt or meta) is left to the text while something is typed in. A stroke that starts a chord is taken and remembered for two seconds.
