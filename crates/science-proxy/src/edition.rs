use std::sync::Mutex;

use science::engine::{Object, gameplayStatics};
use science_log::{debug as writeDebug, warn as writeWarn};

const Label: &str = "SCIENCE! Edition";
const TextClass: &str = "/Script/UMG.TextBlock";
const FontPath: &str = "/Game/Blueprints/Widgets/Fonts/Poppins-Black_Font.Poppins-Black_Font";
const FontSize: f32 = 22.0;
const Color: [f32; 4] = [0.157, 0.888, 0.905, 1.0];
const Shadow: [f32; 4] = [0.0, 0.004, 0.006, 0.85];
const Place: [f64; 2] = [28.0, -18.0];
const OnTop: i32 = 100;

static Added: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

fn alreadyThere(Menu: usize) -> bool {
    Added.lock().map(|List| List.iter().any(|(Known, Path)| *Known == Menu && Object::find(Path).is_some())).unwrap_or(false)
}

pub fn label(Menu: usize) {
    if alreadyThere(Menu) {
        return;
    }
    let Widget = Object(Menu);
    let Some(Canvas) = Widget.getObject("WidgetTree").and_then(|Tree| Tree.getObject("RootWidget")).filter(|Root| Root.className().contains("CanvasPanel")) else {
        writeWarn("title screen: the full screen menu canvas was not found, so the SCIENCE! Edition label is missing");
        return;
    };
    let (Some(Statics), Some(Class), Some(Outer)) = (gameplayStatics(), Object::find(TextClass), Widget.getObject("WidgetTree")) else { return };
    let Some(Text) = Statics
        .call("SpawnObject", |Arguments| {
            Arguments.setObject("ObjectClass", Class);
            Arguments.setObject("Outer", Outer);
        })
        .and_then(|mut Result| Result.getObject("ReturnValue"))
    else {
        return;
    };
    let Font = Object::load("/Script/Engine.Font", FontPath);
    if let Some(mut Info) = Text.value("Font") {
        if Font.is_some() {
            Info.setObject("FontObject", Font);
        }
        Info.set::<f32>("Size", FontSize);
    }
    if let Some(mut Paint) = Text.value("ColorAndOpacity") {
        Paint.set::<[f32; 4]>("SpecifiedColor", Color);
        Paint.set::<u8>("ColorUseRule", 0);
    }
    Text.set::<[f64; 2]>("ShadowOffset", [2.0, 2.0]);
    Text.set::<[f32; 4]>("ShadowColorAndOpacity", Shadow);
    Text.call("SetText", |Arguments| {
        Arguments.setText("InText", Label);
    });
    let Some(Slot) = Canvas
        .call("AddChildToCanvas", |Arguments| {
            Arguments.setObject("Content", Text);
        })
        .and_then(|mut Result| Result.getObject("ReturnValue"))
    else {
        writeWarn("title screen: the SCIENCE! Edition label could not be placed");
        return;
    };
    Slot.call("SetAnchors", |Arguments| {
        if let Some(mut Anchors) = Arguments.value("InAnchors") {
            Anchors.set::<[f64; 2]>("Minimum", [0.0, 1.0]);
            Anchors.set::<[f64; 2]>("Maximum", [0.0, 1.0]);
        }
    });
    Slot.call("SetAlignment", |Arguments| {
        Arguments.set::<[f64; 2]>("InAlignment", [0.0, 1.0]);
    });
    Slot.call("SetPosition", |Arguments| {
        Arguments.set::<[f64; 2]>("InPosition", Place);
    });
    Slot.call("SetAutoSize", |Arguments| {
        Arguments.setBool("InbAutoSize", true);
    });
    Slot.call("SetZOrder", |Arguments| {
        Arguments.set::<i32>("InZOrder", OnTop);
    });
    if let Ok(mut List) = Added.lock() {
        List.retain(|(_, Path)| Object::find(Path).is_some());
        List.push((Menu, Text.path()));
    }
    writeDebug(&format!("title screen: SCIENCE! Edition label added (game font {})", if Font.is_some() { "found" } else { "missing, default font used" }));
}
