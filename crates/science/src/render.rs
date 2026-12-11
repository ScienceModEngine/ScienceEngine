use crate::engine::{Object, world};
use crate::link;
use crate::abi::Text;
use crate::ui::{Color, Element, Image};

pub enum Texture<'a> {
    Game(&'a str),
    Mod(&'a str),
    Shader(Element),
    Object(Object),
}

fn textureObject(Source: Texture) -> Option<Object> {
    match Source {
        Texture::Object(Found) => Some(Found),
        Texture::Shader(Item) => Item.textureObject(),
        Texture::Game(Path) => imageObject(Image::Game(Path)),
        Texture::Mod(Path) => imageObject(Image::Mod(Path)),
    }
}

pub fn imageTexture(Source: Image) -> Option<Object> {
    imageObject(Source)
}

fn imageObject(Source: Image) -> Option<Object> {
    let Link = link()?;
    let Found = unsafe { (Link.Table.imageObject)(Link.Handle, Text::from(&Source.reference())) };
    if Found == 0 { None } else { Some(Object(Found)) }
}

type FlagIndexFn = unsafe extern "system" fn(*const u16, *const u16) -> i32;
type SetFlagFn = unsafe extern "system" fn(usize, u32, bool);
const ShowFlagsAfterSettings: usize = 16;

pub fn captureShows(Capture: Object, Flag: &str, Show: bool) -> bool {
    let Some((Settings, _)) = Capture.fieldPointer("ShowFlagSettings") else { return false };
    if let Some(List) = crate::table::List::of(Capture, "ShowFlagSettings") {
        for Index in 0..List.len() {
            if let Some(mut Entry) = List.element(Index)
                && Entry.getString("ShowFlagName").is_some_and(|Name| Name.eq_ignore_ascii_case(Flag))
            {
                Entry.setBool("Enabled", Show);
            }
        }
    }
    let Find = unsafe { crate::engine::native::<FlagIndexFn>("FEngineShowFlags::FindIndexByName") };
    let Set = unsafe { crate::engine::native::<SetFlagFn>("FEngineShowFlags::SetSingleFlag") };
    let (Some(Find), Some(Set)) = (Find, Set) else { return false };
    let Wide: Vec<u16> = Flag.encode_utf16().chain(std::iter::once(0)).collect();
    let Index = unsafe { Find(Wide.as_ptr(), std::ptr::null()) };
    if Index < 0 {
        return false;
    }
    unsafe { Set(Settings as usize + ShowFlagsAfterSettings, Index as u32, Show) };
    true
}

pub fn keep(Target: Object, Keep: bool) -> bool {
    link().map(|Link| unsafe { (Link.Table.objectKeep)(Target.0, Keep) }).unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Material(pub Object);

impl Material {
    pub fn find(Path: &str) -> Option<Material> {
        Object::find(Path).or_else(|| Object::load("", Path)).map(Material)
    }

    pub fn instance(self) -> Option<MaterialInstance> {
        let Library = Object::find("/Script/Engine.Default__KismetMaterialLibrary")?;
        let Context = world()?;
        let mut Result = Library.call("CreateDynamicMaterialInstance", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("Parent", self.0);
            Arguments.set::<u8>("CreationFlags", 1);
        })?;
        let Created = Result.getObject("ReturnValue")?;
        keep(Created, true);
        Some(MaterialInstance(Created))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MaterialInstance(pub Object);

impl MaterialInstance {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn scalar(self, Name: &str, Value: f32) -> MaterialInstance {
        self.0.call("SetScalarParameterValue", |Arguments| {
            Arguments.setName("ParameterName", Name);
            Arguments.set::<f32>("Value", Value);
        });
        self
    }

    pub fn vector(self, Name: &str, Value: Color) -> MaterialInstance {
        self.0.call("SetVectorParameterValue", |Arguments| {
            Arguments.setName("ParameterName", Name);
            Arguments.set::<[f32; 4]>("Value", Value.values());
        });
        self
    }

    pub fn texture(self, Name: &str, Source: Texture) -> MaterialInstance {
        let Later = match Source {
            Texture::Mod(Path) => Some(Image::Mod(Path).reference()),
            Texture::Game(Path) => Some(Image::Game(Path).reference()),
            _ => None,
        };
        match textureObject(Source) {
            Some(Found) => self.setTexture(Name, Found),
            None => {
                if let Some(Reference) = Later {
                    self.textureWhenReady(Name.to_string(), Reference, 40);
                }
            }
        }
        self
    }

    fn setTexture(self, Name: &str, Found: Object) {
        self.0.call("SetTextureParameterValue", |Arguments| {
            Arguments.setName("ParameterName", Name);
            Arguments.setObject("Value", Found);
        });
    }

    fn textureWhenReady(self, Name: String, Reference: String, Tries: u32) {
        let Path = self.0.path();
        crate::engine::runLater(std::time::Duration::from_millis(500), move || {
            if Object::find(&Path) != Some(self.0) {
                return;
            }
            let Found = link().map(|Link| unsafe { (Link.Table.imageObject)(Link.Handle, Text::from(&Reference)) }).unwrap_or(0);
            if Found != 0 {
                self.setTexture(&Name, Object(Found));
            } else if Tries > 0 {
                self.textureWhenReady(Name, Reference, Tries - 1);
            }
        });
    }

    pub fn applyTo(self, Target: Object, Slot: i32) -> bool {
        if Target.function("SetMaterial").is_some() {
            Target.call("SetMaterial", |Arguments| {
                Arguments.set::<i32>("ElementIndex", Slot);
                Arguments.setObject("Material", self.0);
            });
            return true;
        }
        meshes(Target).into_iter().map(|Mesh| self.applyTo(Mesh, Slot)).fold(false, |Any, Done| Any | Done)
    }

    pub fn release(self) {
        keep(self.0, false);
    }
}

pub fn meshes(Actor: Object) -> Vec<Object> {
    components(Actor, "/Script/Engine.MeshComponent")
}

pub fn components(Actor: Object, ClassPath: &str) -> Vec<Object> {
    let Some(Class) = Object::find(ClassPath) else { return Vec::new() };
    let Some(mut Result) = Actor.call("K2_GetComponentsByClass", |Arguments| {
        Arguments.setObject("ComponentClass", Class);
    }) else {
        return Vec::new();
    };
    let Some(Raw) = Result.get::<[u64; 2]>("ReturnValue") else { return Vec::new() };
    let (Data, Count) = (Raw[0] as *const usize, (Raw[1] & 0xFFFF_FFFF) as usize);
    if Data.is_null() {
        return Vec::new();
    }
    (0..Count.min(256)).map(|Index| Object(unsafe { *Data.add(Index) })).filter(|Found| Found.0 != 0).collect()
}
