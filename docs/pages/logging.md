# Logging and errors

Everything goes to `SCIENCE/SCIENCE.log` and to the in-game console. Each line carries its source. For a mod the source is its identity.

```
science::debug("recipe table has 340 rows");
science::info("loaded 12 recipes");
science::warn("recipe 4 has no icon");
science::error("could not read settings");
Science.alert("Settings missing", "using defaults");
```

`debug` lines go to the log file; the console shows them only after `verbose on`. `alert` writes an error line and shows a card in the bottom right corner of the screen.

## Load errors

A mod fails to load when:

- Windows cannot load the DLL, for example because a dependency is missing.
- It has no `scienceModInfo` and `scienceModStart` exports, so it was not built with `scienceMod!`.
- It was built for a different mod ABI version.
- Its identity is invalid or already used.
- Its `start` returned `Err` or panicked.

Each case shows the load error popup with the reason. Event and key patches the mod added before failing are removed.

## Crash attribution

SCIENCE! tracks which mod is running on each thread. When a mod's handler runs, the mod's identity is the active source.

- A panic is logged with the active source and written to `SCIENCE/Crashes`.
- A processor exception (access violation, illegal instruction, stack overflow, divide by zero) is reported when it happens in SCIENCE! or mod code, while a mod handler is running, or with SCIENCE! or mod code on the faulting thread's stack. The report names the module, offset, accessed address and owner.
- Exceptions in game or Wine code with no SCIENCE! involvement are not reported. Many of them are handled and harmless.

At most 20 exception reports are written per run.
