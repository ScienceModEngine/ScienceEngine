use std::collections::HashMap;
use std::sync::Mutex;

use crate::engine::{Object, gameplayStatics, library};

const MeshClass: &str = "/Script/Engine.StaticMesh";
const MeshDefaults: &str = "/Script/Engine.Default__StaticMesh";
const TransientPackage: &str = "/Engine/Transient";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub Position: [f64; 3],
    pub Uv: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjOptions {
    pub Scale: f64,
    pub ZUp: bool,
}

impl Default for ObjOptions {
    fn default() -> Self {
        ObjOptions { Scale: 1.0, ZUp: false }
    }
}

static Built: Mutex<Option<HashMap<String, (usize, String)>>> = Mutex::new(None);

fn cached(Name: &str) -> Option<Object> {
    let (Address, Path) = Built.lock().ok()?.as_ref()?.get(Name).cloned()?;
    if Object::find(&Path).map(|Found| Found.0) == Some(Address) {
        return Some(Object(Address));
    }
    if let Ok(mut Map) = Built.lock()
        && let Some(Known) = Map.as_mut()
    {
        Known.remove(Name);
    }
    crate::warn(&format!("models: {Name} was freed by the engine; building it again"));
    None
}

pub fn parseObj(Text: &str, Options: ObjOptions) -> Vec<[Corner; 3]> {
    let mut Positions: Vec<[f64; 3]> = Vec::new();
    let mut Uvs: Vec<[f64; 2]> = Vec::new();
    let mut Triangles = Vec::new();
    let number = |Value: Option<&str>| Value.and_then(|Found| Found.parse::<f64>().ok()).unwrap_or(0.0);
    for Line in Text.lines() {
        let mut Parts = Line.split_whitespace();
        match Parts.next() {
            Some("v") => {
                let (X, Y, Z) = (number(Parts.next()), number(Parts.next()), number(Parts.next()));
                let Point = if Options.ZUp { [X, Y, Z] } else { [X, Z, Y] };
                Positions.push(Point.map(|Axis| Axis * Options.Scale));
            }
            Some("vt") => {
                let (U, V) = (number(Parts.next()), number(Parts.next()));
                Uvs.push([U, 1.0 - V]);
            }
            Some("f") => {
                let Corners: Vec<Corner> = Parts
                    .filter_map(|Token| {
                        let mut Indices = Token.split('/');
                        let resolve = |Raw: Option<&str>, Count: usize| -> Option<usize> {
                            let Index = Raw.filter(|Found| !Found.is_empty())?.parse::<i64>().ok()?;
                            let Resolved = if Index < 0 { Count as i64 + Index } else { Index - 1 };
                            (Resolved >= 0 && (Resolved as usize) < Count).then_some(Resolved as usize)
                        };
                        let Position = Positions[resolve(Indices.next(), Positions.len())?];
                        let Uv = resolve(Indices.next(), Uvs.len()).map(|Index| Uvs[Index]).unwrap_or([0.0, 0.0]);
                        Some(Corner { Position, Uv })
                    })
                    .collect();
                for Index in 1..Corners.len().saturating_sub(1) {
                    let Triangle = [Corners[0], Corners[Index], Corners[Index + 1]];
                    Triangles.push(if Options.ZUp { Triangle } else { [Triangle[0], Triangle[2], Triangle[1]] });
                }
            }
            _ => {}
        }
    }
    Triangles
}

fn idOf(Result: Option<crate::engine::Params>) -> Option<i32> {
    let mut Result = Result?;
    Result.get::<i32>("ReturnValue")
}

pub fn build(Name: &str, Triangles: &[[Corner; 3]], Material: Option<Object>) -> Option<Object> {
    if Triangles.is_empty() {
        return None;
    }
    if let Some(Known) = cached(Name) {
        return Some(Known);
    }
    let (Statics, Class, Package) = (gameplayStatics()?, Object::find(MeshClass)?, Object::find(TransientPackage)?);
    let Mesh = Statics
        .call("SpawnObject", |Arguments| {
            Arguments.setObject("ObjectClass", Class);
            Arguments.setObject("Outer", Package);
        })?
        .getObject("ReturnValue")?;
    crate::render::keep(Mesh, true);
    let Description = library(MeshDefaults)?
        .call("CreateStaticMeshDescription", |Arguments| {
            Arguments.setObject("Outer", Mesh);
        })?
        .getObject("ReturnValue")?;
    let Group = idOf(Description.call("CreatePolygonGroup", |_| {}))?;
    Description.call("SetPolygonGroupMaterialSlotName", |Arguments| {
        if let Some(mut Id) = Arguments.value("PolygonGroupID") {
            Id.set::<i32>("IDValue", Group);
        }
        Arguments.setName("SlotName", "Main");
    });
    for Triangle in Triangles {
        let mut Instances = [0i32; 3];
        for (Slot, Point) in Triangle.iter().enumerate() {
            let Vertex = idOf(Description.call("CreateVertex", |_| {}))?;
            Description.call("SetVertexPosition", |Arguments| {
                if let Some(mut Id) = Arguments.value("VertexID") {
                    Id.set::<i32>("IDValue", Vertex);
                }
                Arguments.set::<[f64; 3]>("Position", Point.Position);
            });
            let Instance = idOf(Description.call("CreateVertexInstance", |Arguments| {
                if let Some(mut Id) = Arguments.value("VertexID") {
                    Id.set::<i32>("IDValue", Vertex);
                }
            }))?;
            Description.call("SetVertexInstanceUV", |Arguments| {
                if let Some(mut Id) = Arguments.value("VertexInstanceID") {
                    Id.set::<i32>("IDValue", Instance);
                }
                Arguments.set::<[f64; 2]>("UV", Point.Uv);
                Arguments.set::<i32>("UVIndex", 0);
            });
            Instances[Slot] = Instance;
        }
        Description.call("CreateTriangle", |Arguments| {
            if let Some(mut Id) = Arguments.value("PolygonGroupID") {
                Id.set::<i32>("IDValue", Group);
            }
            if let Some(mut Corners) = Arguments.list("VertexInstanceIDs")
                && Corners.resize(3)
            {
                for (Index, Instance) in Instances.iter().enumerate() {
                    if let Some(mut Id) = Corners.element(Index) {
                        Id.set::<i32>("IDValue", *Instance);
                    }
                }
            }
        });
    }
    Mesh.call("BuildFromStaticMeshDescriptions", |Arguments| {
        if let Some(mut Descriptions) = Arguments.list("StaticMeshDescriptions")
            && Descriptions.resize(1)
        {
            Descriptions.set::<usize>(0, Description.0);
        }
        Arguments.setBool("bBuildSimpleCollision", true);
        Arguments.setBool("bFastBuild", false);
    })?;
    if let Some(Material) = Material {
        Mesh.call("SetMaterial", |Arguments| {
            Arguments.set::<i32>("MaterialIndex", 0);
            Arguments.setObject("NewMaterial", Material);
        });
    }
    if let Ok(mut Map) = Built.lock() {
        Map.get_or_insert_with(HashMap::new).insert(Name.to_string(), (Mesh.0, Mesh.path()));
    }
    let Bounds = Mesh.call("GetBounds", |_| {}).and_then(|mut Result| Result.value("ReturnValue")).and_then(|Found| Found.get::<[f64; 3]>("BoxExtent"));
    crate::info(&format!("models: built {Name} ({} triangle(s)) as {}, extent {Bounds:?}", Triangles.len(), Mesh.path()));
    Some(Mesh)
}

pub fn fromObj(Name: &str, Text: &str, Options: ObjOptions, Material: Option<Object>) -> Option<Object> {
    build(Name, &parseObj(Text, Options), Material)
}

pub fn load(Path: &str, Options: ObjOptions, Material: Option<Object>) -> Option<Object> {
    if let Some(Known) = cached(Path) {
        return Some(Known);
    }
    let Bytes = crate::assetBytes(Path)?;
    fromObj(Path, &String::from_utf8_lossy(&Bytes), Options, Material)
}

pub fn get(Name: &str) -> Option<Object> {
    cached(Name)
}
