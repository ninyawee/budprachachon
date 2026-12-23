# App design record

Written 2026-12-10. Update it when a decision changes.

## Who and where (guesses are marked)

- One person holding a Linux phone (Omarchy Mobile; checked against a Pixel 5, 360 × 692 points) with a USB card reader hanging off it. Also runs on a desktop at phone size.
- Guess: they read someone's card to check it or to copy its details into another app. Nothing here was confirmed with a user.
- Reads Thai. Labels use the wording printed on the card.

## Routine

| Activity | How often |
|---|---|
| Insert a card, read what it says | every use |
| Copy one value (usually the ID number) into another app | most uses |
| Sort out a reader or service that is not ready | rarely |

## Rules from corrections

- 2026-12-10, Ben: "lean but not usable for real world"; people copy part of a field, drag to select, and need to see the card. Rule: every value on screen is something to copy from, whole or in part, and the parts offered are the ones forms ask for. The question that would have caught it: "what exactly does the person paste, and into what box?"

## Decisions

- The card is drawn at the top in the layout of the real one, as a stand-in to check against the plastic. It is not a copy of the artwork.
- Each fact is a row: its value, then chips for its parts. Tap the value to copy all of it, drag (mouse) to copy a stretch, tap a chip to copy one part. A chip shows a small caption and the bare value it copies.
- Address chips drop the label word (แขวงสีลม gives สีลม), because form boxes are already labelled.
- Dates offer dd/mm/yyyy in พ.ศ. and ค.ศ., and ISO. The birth date also offers the age.
- The ID number row shows the dashed form; its chip gives the 13 bare digits.
- Under the ID number, one row unfolds what each group of digits says. It is folded at first and again for each card, since most uses only copy the number. Its facts copy like the others. It names the office that gave the number, and says the number proves neither nationality, birthplace nor address.
- The bottom bar always shows what the last action put on the clipboard, then "copy everything" and "save photo". "Save photo" is greyed with its reason while the photo is still being read.
- A card that was read stays after it leaves the reader, marked as removed. (Guess: the card goes back to its owner before the form is finished.) An unfinished read is dropped.
- Correction from the user: "keep history until close app". Every card read since the window opened is kept, in a strip of names (newest first) shown once there are two; tapping a name goes back to that card. Reading the same person again replaces their entry. Nothing is written to disk, so closing the app is what forgets; "ลบใบนี้" forgets one card sooner.
- The laser ID from the back of the card is shown; e-KYC forms ask for it.
- Cards that are not Thai ID cards are ignored without comment.
- Light and dark follow the system.

## Not built

- History of past cards, health data on screen (the library reads it), copying the photo to the clipboard.

## Checks

- Tests drive the real view: tap a value, tap chips, unfold the digits, drag across a value, copy everything, hand the card back and clear.
- Seen rendered on an x86_64 Omarchy desktop at 412 wide with the simulated card.
- The unfolded digits seen at 360 wide with the simulated card, on a headless display.
- Not seen: this version with a real card; anything on the Pixel 5 (its screen was locked).
- Finger drag on a touch screen scrolls instead of selecting; chips cover partial copying there.
