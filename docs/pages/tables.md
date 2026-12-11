# Data tables

Most of the game's content is rows in data tables: items, recipes, buffs, NPCs, quests, loot. `science::table` reads and changes those tables while the game runs. The game looks rows up live, so a row a mod adds is seen by the game, its menus and its saves.

## Reading a table

Asset paths stored in rows: [Finding game assets](game-paths.md).

```
use science::table::Table;

let Recipes = Table::find("/Game/Blueprints/DataTables/DT_Recipes.DT_Recipes").ok_or("no recipe table")?;
for Name in Recipes.names() {
    let Row = Recipes.row(&Name).unwrap();
    science::info(&format!("{Name} makes {:?}", Row.rowName("ItemToCreate")));
}
```

`row` returns a `Value`: a view of the row's memory, with fields read by name.

## Values

A `Value` is a struct the game knows about: a table row, a struct field, a function parameter.

| Call | Does |
| --- | --- |
| `get::<T>(Name)`, `set::<T>(Name, V)` | read or write a plain field (numbers, enums as `u8`) |
| `getBool`, `setBool` | bool fields, including packed bits |
| `getName`, `setName` | names (`FName`) |
| `getString`, `setString` | strings (`FString`) |
| `getText`, `setText` | display text (`FText`) |
| `getObject`, `setObject` | object references |
| `field(Name)` | a nested struct, as a `Value` |
| `list(Name)` | an array field, as a `List` |
| `rowName(Name)`, `setRowName(Name, Row)` | a row handle field (most tables point at other rows this way) |

`Value::new(Struct)` makes a new, properly constructed struct, and `copy()` makes an owned copy. Owned values free themselves when dropped.

A `List` has `len`, `get::<T>(Index)`, `set`, `element(Index)` for struct elements, `names()`, `objects()`, `resize(Count)` and `push()`. New elements are constructed by the engine, so row handles inside them work.

## Changing a table

Make table changes inside `Science.onTables`:

```
fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(|| {
        let Recipes = Table::find("/Game/Blueprints/DataTables/DT_Recipes.DT_Recipes").unwrap();
        let Row = Recipes.copyRow("recipe_bandage").unwrap();
        Recipes.add("recipe_my_bandage", &Row);
        Recipes.remove("recipe_weapon_pipe");
    });
    Ok(())
}
```

The game frees its tables when it changes maps and loads them again from disk when it needs them, so a change made once would be lost. SCIENCE! runs the `onTables` setup right away and again each time a table it changed is loaded, so the changes are always there. The setup should only change tables: it may run many times.

- `add` adds a row, or replaces the row with that name.
- `remove` removes a row.
- `newRow()` gives an empty row of the table's type, `copyRow(Name)` a copy of an existing one.
- Composite tables (like the global item table) are built from parent tables. Adding to one adds to its last parent table and rebuilds it; `holderOf(Name)` finds the parent that holds a row.

Changes are tied to the mod that made them. If the mod fails, SCIENCE! undoes them: added rows are removed and replaced or removed rows come back.

Register `onTables` in `Start`, before the game opens menus that list the rows. Mods that add rows the players see must be `Both` side, so the server and every player have the same rows.

## Objects

- `Object::all(ClassPath)` lists every live object of a class, subclasses included.
- `object.isA(Class)` and `object.isAPath(ClassPath)` check an object's class.
- `object.value(Name)` and `object.list(Name)` view struct and array properties of an object.
- `object.markDirty(Name)` tells the game to send a changed property to players. The game only sends properties marked this way.
- `engine::gameMode()` and `engine::gameState()` return the current game mode (server only) and game state.
- `engine::runLater(Delay, Task)` runs a task on the game thread after a delay.
- In an event handler, `Event::object()` is the object the event ran on and `paramValue(Name)` a struct parameter.
