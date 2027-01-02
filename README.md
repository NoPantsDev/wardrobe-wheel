# Wardrobe Wheel

A **CLOTHES** tab for the weapon wheel. Take off and put on every layer, one slot at a time.

> **18+** This mod can show nudity.

A [VISE](https://github.com/letilav0/VISE) plugin for the Xbox build 1.0.2.1. It adds the tab, and the
plain underwear the game puts under skirts as an item of its own.

## Install

1. Copy `wardrobe_wheel.asi` and `wardrobe_wheel.ini` into the `plugins` folder next to your launcher.
2. Start the game. `vise.log` should say `wardrobe_wheel: ready`.

Needs VISE with plugin ABI 1.6 or later (hooks checked against 1.2.1). To uninstall, delete both files.

## Use

Open the weapon wheel and press **RB / Q** until you reach CLOTHES.

| Slot | Covers |
|---|---|
| Top | shirts, sweaters, dresses, jumpsuits, bodysuits |
| Bra / Pasties | bras, pasties, lingerie, swimsuits |
| Bottoms | pants, shorts, skirts |
| Underwear | underwear |
| Shoes | shoes, boots, socks |
| Accessories | glasses, jewelry, watches, bandanas, belts, scarves, gloves |
| Jackets | jackets, coats, hoodies, vests |
| Update Current Outfit | not clothing: see below |

- **A / Enter** or **D-pad down** takes the slot's pieces off, or puts the same pieces back on.
- Closing the wheel without having toggled anything toggles the selected slot.
- **Update Current Outfit** tells the game what you are wearing now, so the wardrobe can save it. Until then the game
  still counts the pieces you took off as worn. Your saved outfits are not changed.
- A look without a top or bottoms, or a skirt without the underwear it came with, stays that way when you load a save,
  save it as an outfit or put it on again. Without the mod the game adds default clothes to it.
- **B** closes the wheel without changing anything.
- **Basic Underwear**, which the game puts under some skirts by itself, is listed with Lucia's other underwear in the
  wardrobe. Without the mod the item is gone, but outfits that have it should keep it.

Labels are in English or German. Set `language` in `wardrobe_wheel.ini` to `auto`, `en` or `de`.

## Known limits

- It stays off while `bbc_mods.dll` is loaded, because that mod brings its own CLOTHES tab.
- It hooks the game's text lookup. Text that other mods set with `VISE::_TEXT_SET` may be missing in some places.
- If another launcher or mod has already changed that lookup, the labels go through VISE's text overrides instead. The
  game's ITEMS tab is then labelled in English or German only.

## Reporting a problem

Open an issue here and attach `vise.log` and `logs\wardrobe-wheel.log`. Please do not report problems with this port to
the authors of bbc-mods or VISE.

## Build

    cargo build --release
    cargo test --release

Rename `target\release\wardrobe_wheel.dll` to `wardrobe_wheel.asi`. One more test places every hook in your own copy of
the game image without running it:

    set WARDROBE_WHEEL_GAME_EXE=C:\path\to\game_scarlett_master.exe
    cargo test --release --test real_exe -- --include-ignored

## Credits and license

An unofficial port of the Undress wheel tab from [bbc-mods](https://github.com/fxceless/bbc-mods) by fxceless and
contributors, taken from v0.7.74 (commit 917765d) and modified in December 2026: moved to VISE's plugin API, reduced to
the wheel tab, and extended to more kinds of clothing.

GPL-3.0-or-later, see [LICENSE](LICENSE). If you share the plugin, you must offer its source code too.

Not affiliated with or endorsed by the makers of the game, bbc-mods or VISE. No game files are included.
