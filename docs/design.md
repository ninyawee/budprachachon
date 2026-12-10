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

## Decisions

- One screen. With no card it says the one thing to do next; with a card it shows the card.
- The ID number is the largest thing on the card screen. Tapping it copies the bare 13 digits; every other row copies what it shows.
- Text appears as soon as it is read (well under a second). The photo takes longer and shows its progress in its own frame until it is there.
- Pulling the card clears the screen. What is shown is always the card in the reader, and nobody's details stay up after they take their card back.
- Cards that are not Thai ID cards are ignored without comment; a security key left plugged in must not raise an error.
- Light and dark follow the system.

## Not built

- Saving or sharing the photo, history of past cards, health data and laser ID on screen (the library reads both).

## Checks

- Seen rendered on an x86_64 Omarchy desktop at 412 × 892: waiting, reading, card with photo arriving, card complete, service down; and a real card.
- Tap to copy: built, not exercised by a real tap.
- Pixel 5: the app starts and opens a 360 × 692 window; the screen was locked, so nothing was seen.
