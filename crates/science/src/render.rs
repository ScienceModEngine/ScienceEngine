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
        if let Some(Found) = textureObject(Source) {
            self.0.call("SetTextureParameterValue", |Arguments| {
                Arguments.setName("ParameterName", Name);
                Arguments.setObject("Value", Found);
            });
        }
        self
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
    let Some(Class) = Object::find("/Script/Engine.MeshComponent") else { return Vec::new() };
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
