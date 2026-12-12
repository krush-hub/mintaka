# The Mintaka mark

Mintaka is named after the star in Orion's Belt: a large four-pointed star
with two smaller companions, inside an incomplete orbit ring, on a deep
navy tile with a teal-to-indigo gradient.

| File | What it is |
|---|---|
| `icon.svg` | The full-color app icon |
| `icon-flat.svg` | The same without gradients, for flat contexts |
| `icon-mono.svg` | The mark alone in white, for one-color uses (notifications, themed icons) |
| `icon-512.png` | `icon.svg` at 512 × 512 |

The apps draw the mark themselves from the same geometry:
`desktop/app/src/mark.rs` (the Windows icon, tray and notifications at every
size) and `android/app/src/main/res/drawable/ic_launcher_*.xml` and
`ic_notification.xml`.

Colors: tile gradient `#06333a` → `#0d1738` → `#1d1145`, stars `#1fd6c1` →
`#3fd2e8`, orbit ring `#37d8cf`.

Mintaka is a fork of NectarLink (thtbee); this mark replaces the original
NectarLink mark, which remains the upstream project's trademark.
