# Fix pass: deferred findings (Design)

> Clears the minor findings deferred from M1 through M6b. The user asked
> to continue and fix them ("Lanjut dan perbaiki"). The decisions are mine;
> the user can correct them.

## Intent

Each milestone ended with a list of small findings that were reported and
left for later. Some of them can still cause a misprint or lose work. This
pass fixes those, and records why the others stay as they are.

## Anti-goals

- A JPG that prints rotated or mirrored compared to how Windows shows it.
- Printed files without a matching run record and lock.
- Canvas edits lost when the window is closed.
- A second launch changing the database under the running app.

## Fixes

### Printing and data

1. **One app per data folder.** At launch, the app takes an exclusive lock
   on `kemxtri.lock` in the data folder before it opens the database.
   - If the lock is taken, the launch hands over to the running window and
     exits. It never migrates the database.
   - This also covers two first launches racing to migrate.
2. **Generate commits before files appear.**
   - The PDF and the data file are written as `.part` files first.
   - Then the run and the lock are recorded, and the files are moved into
     place.
   - If recording fails, the `.part` files are removed and nothing is
     printed without a record.
3. **Empty file names.** A project or wristband name that leaves nothing
   after cleaning (only dots or spaces) becomes "Project" or "Wristband"
   in file names.
4. **JPG artwork.**
   - Every JPG is fully decoded when it is imported, so a damaged file is
     refused at import rather than at print.
   - A JPG whose EXIF orientation is not "upright" is refused with this
     message: "This JPG is stored rotated or mirrored. Save it upright
     (without rotation) and choose it again." _(call: refuse rather than
     rotate. This follows the earlier rule "reject, never guess".
     Artwork exported from design tools is stored upright.)_
5. **Artwork cache.**
   - The PDF writer reuses an embedded artwork by the artwork's own unique
     id, not by its memory address.
   - The address could be reused by a different artwork.

### Files and backups

6. **Unused artwork files.**
   - At launch, before the window starts, artwork files that no artwork
     refers to are deleted from `assets\`.
   - Backups and project files carry their own copies.
7. **Newest backup.**
   - Only real KEMXTRI backups count, meaning zips whose manifest says
     "KEMXTRI Console".
   - Each one's time is the time in its manifest.
8. **Extraction limits.** A backup's or project file's database may unpack
   to at most 4 GiB, and each artwork file to at most 256 MB. Anything
   larger is refused as not a backup or not a project.
9. **Replace confirm.**
   - "Replace {name}?" names the project as it is called on this PC.
   - If the file's name differs, the description says the project is
     replaced with "{file name}" from the file.

### Console UI

10. **Closing the window with unsaved canvas edits** asks first, with the
    same dialog as leaving the page. This covers the title bar button,
    Alt+F4 and the taskbar.
11. **Number fields** keep the typed text while typing, so a value can be
    typed through numbers outside the limits (QR size "12" passes "1").
    When the stored value differs from the typed number (clamped, or an
    angle turned into 0–360), the field says "Applied as {value}".
12. **The canvas keeps the previous drawing** of the row and of each element
    while the next one loads, instead of going blank.
13. **Previews re-render** when the window moves to a screen with another
    scale.
14. **Link buttons** get `nativeButton={false}`. One project's query key
    becomes `["projects", "one", id]`.

## Left as they are

- **Restore keeps the database locked while it writes the safety backup.**
  That lock is what guarantees nothing changes between the safety backup
  and the swap. Restore is a deliberate one-off behind a dialog.
- **Artwork import keeps the database locked while it checks and stores
  the file.** The file is at most 5 MB, the lock lasts tens of
  milliseconds, and check, store and insert stay atomic.
- **The PDF is built in memory.** Its size is bounded by the
  100,000-row cap.
- **Appending data keeps the existing rows as strings** while checking
  duplicates. This is bounded by the same cap.
- **Module facades build their own SQLite adapter.** Every module does it
  the same way, and it has no effect for the user.
- **Deleting a project keeps its retired codes and its export runs.**
  - Retired codes must never be issued again.
  - The runs are the record of sheets that were printed.
  - Importing the project file brings its own history back.
- **Whether the startup error dialog stays open** can only be checked on a
  real PC. The user is asked to check it once.
