# screen-capture

A package bringing **the type of what Screen Capture keeps**: `screen-capture.session` (`type.yaml`), the object holding the captures a person has open in the app and those closed that can still be reopened. A doc page imports it by name (`packageList: [{ name: screen-capture }]`) and then knows the object the app wrote: its partition, its kinds, the versions of each image.

<!--renderComp=DiagramText-->
```text
Captures (screen-capture.session)                    written by the app alone
  item/local/   partition local, out of git           (the files of the asset layer, by react-doc's Rust core)
    session              the tabs: open, closed
    capture.{id}         a capture: name, time, size,
                         what is drawn over it, where
                         it was saved
    capture.{id}.image   its image (PNG), a version
                         per change; managed by the
                         item of its capture
```

## What it holds

| kind | key | holds |
| --- | --- | --- |
| `session` | `session` | `{ number, tabList, activeId, closedList: [{ id, time, index }], rectLast }`: the tabs in their order, the one shown, the closed ones, the newest first |
| `capture` | `capture.{id}` | a capture: `{ id, kind: image \| record, name, number, time, mode, width, height, source, imageVersion, annotationList, saved, deleted, record }` |
| `capture-image` | `capture.{id}.image` | the image of a capture, PNG; every cut, new size and drawing made part of it is a version, and `imageVersion` of the capture names the one shown |

Nothing comes in from a doc page (`isIncomingRefused`): the app is where a capture changes. The settings of the app are a second object, of type `app-config.config` (the package app-config, which this one depends on).

The package brings no mode of its own yet: a doc page shows the object with the built-in overview.
