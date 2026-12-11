use std::collections::HashMap;
use std::sync::Mutex;

use crate::engine::{Object, gameplayStatics, library};

const MeshClass: &str = "/Script/Engine.StaticMesh";
const MeshDefaults: &str = "/Script/Engine.Default__StaticMesh";
const TransientPackage: &str = "/Engine/Transient";
const DefaultMaterial: &str = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial";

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
    parseObjParts(Text, Options).into_iter().flat_map(|(_, Triangles)| Triangles).collect()
}

pub fn parseObjParts(Text: &str, Options: ObjOptions) -> Vec<(String, Vec<[Corner; 3]>)> {
    let mut Positions: Vec<[f64; 3]> = Vec::new();
    let mut Uvs: Vec<[f64; 2]> = Vec::new();
    let mut Groups: Vec<(String, Vec<[Corner; 3]>)> = Vec::new();
    let mut Current = String::new();
    let number = |Value: Option<&str>| Value.and_then(|Found| Found.parse::<f64>().ok()).unwrap_or(0.0);
    for Line in Text.lines() {
        let mut Words = Line.split_whitespace();
        match Words.next() {
            Some("o") | Some("g") => {
                Current = Words.collect::<Vec<_>>().join(" ");
            }
            Some("v") => {
                let (X, Y, Z) = (number(Words.next()), number(Words.next()), number(Words.next()));
                let Point = if Options.ZUp { [X, -Y, Z] } else { [X, Z, Y] };
                Positions.push(Point.map(|Axis| Axis * Options.Scale));
            }
            Some("vt") => {
                let (U, V) = (number(Words.next()), number(Words.next()));
                Uvs.push([U, 1.0 - V]);
            }
            Some("f") => {
                let Corners: Vec<Corner> = Words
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
                let Slot = match Groups.iter().position(|(Name, _)| *Name == Current) {
                    Some(Found) => Found,
                    None => {
                        Groups.push((Current.clone(), Vec::new()));
                        Groups.len() - 1
                    }
                };
                for Index in 1..Corners.len().saturating_sub(1) {
                    Groups[Slot].1.push([Corners[0], Corners[Index], Corners[Index + 1]]);
                }
            }
            _ => {}
        }
    }
    Groups.retain(|(_, Triangles)| !Triangles.is_empty());
    Groups
}

const DescriptionOffset: usize = 0x28;
const VertexElementsOffset: usize = 0x50;
const ComputeNormals: u32 = 1;
const ComputeTangents: u32 = 2;

type TriangleNormals = unsafe extern "C" fn(*mut u8, f32, *const u16);
type VertexNormals = unsafe extern "C" fn(*mut u8, u32);

fn computeNormals(Description: Object, Vertices: i32) -> bool {
    let Counted = Description.call("GetVertexCount", |_| {}).and_then(|mut Result| Result.get::<i32>("ReturnValue"));
    if Counted != Some(Vertices) {
        crate::warn(&format!("models: the mesh description reports {Counted:?} vertices, not {Vertices}; normals are not computed"));
        return false;
    }
    let Mesh = (Description.0 + DescriptionOffset) as *mut u8;
    let Elements = unsafe { std::ptr::read_unaligned(Mesh.add(VertexElementsOffset) as *const usize) };
    if Elements == 0 {
        crate::warn("models: the mesh description has no vertex list where expected; normals are not computed");
        return false;
    }
    let Found = unsafe {
        (
            crate::engine::native::<TriangleNormals>("FStaticMeshOperations::ComputeTriangleTangentsAndNormals"),
            crate::engine::native::<VertexNormals>("FStaticMeshOperations::ComputeTangentsAndNormals"),
        )
    };
    let (Some(Triangles), Some(Corners)) = Found else {
        crate::warn("models: the engine's normal functions were not found; models will look black");
        return false;
    };
    unsafe {
        Triangles(Mesh, 0.0, std::ptr::null());
        Corners(Mesh, ComputeNormals | ComputeTangents);
    }
    true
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
    let Look = Material.or_else(|| Object::load("/Script/Engine.MaterialInterface", DefaultMaterial));
    let SlotName = Look
        .and_then(|Look| {
            Mesh.call("AddMaterial", |Arguments| {
                Arguments.setObject("Material", Look);
            })
        })
        .and_then(|mut Result| Result.getName("ReturnValue"))
        .filter(|Found| !Found.is_empty() && Found != "None")
        .unwrap_or_else(|| "Main".to_string());
    let Group = idOf(Description.call("CreatePolygonGroup", |_| {}))?;
    Description.call("SetPolygonGroupMaterialSlotName", |Arguments| {
        if let Some(mut Id) = Arguments.value("PolygonGroupID") {
            Id.set::<i32>("IDValue", Group);
        }
        Arguments.setName("SlotName", &SlotName);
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
    let Normals = computeNormals(Description, (Triangles.len() * 3) as i32);
    Mesh.call("BuildFromStaticMeshDescriptions", |Arguments| {
        if let Some(mut Descriptions) = Arguments.list("StaticMeshDescriptions")
            && Descriptions.resize(1)
        {
            Descriptions.set::<usize>(0, Description.0);
        }
        Arguments.setBool("bBuildSimpleCollision", true);
        Arguments.setBool("bFastBuild", false);
    })?;
    if let Ok(mut Map) = Built.lock() {
        Map.get_or_insert_with(HashMap::new).insert(Name.to_string(), (Mesh.0, Mesh.path()));
    }
    let Bounds = Mesh.call("GetBounds", |_| {}).and_then(|mut Result| Result.value("ReturnValue")).and_then(|Found| Found.get::<[f64; 3]>("BoxExtent"));
    crate::info(&format!("models: built {Name} ({} triangle(s), normals {Normals}, material slot {SlotName}) as {}, extent {Bounds:?}", Triangles.len(), Mesh.path()));
    Some(Mesh)
}

pub fn fromObj(Name: &str, Text: &str, Options: ObjOptions, Material: Option<Object>) -> Option<Object> {
    build(Name, &parseObj(Text, Options), Material)
}

pub fn setMaterial(Mesh: Object, Material: Object) -> bool {
    let Some(Slots) = crate::table::List::of(Mesh, "StaticMaterials") else { return false };
    if Slots.len() == 0 {
        return Mesh
            .call("AddMaterial", |Arguments| {
                Arguments.setObject("Material", Material);
            })
            .is_some();
    }
    Slots.element(0).is_some_and(|mut Slot| Slot.setObject("MaterialInterface", Some(Material)))
}

pub fn material(Mesh: Object) -> Option<Object> {
    crate::table::List::of(Mesh, "StaticMaterials")?.element(0)?.getObject("MaterialInterface")
}

pub fn load(Path: &str, Options: ObjOptions, Material: Option<Object>) -> Option<Object> {
    if let Some(Known) = cached(Path) {
        if let Some(Look) = Material {
            setMaterial(Known, Look);
        }
        return Some(Known);
    }
    let Bytes = crate::assetBytes(Path)?;
    fromObj(Path, &String::from_utf8_lossy(&Bytes), Options, Material)
}

pub fn loadParts(Path: &str, Options: ObjOptions, Material: Option<Object>) -> Vec<(String, Object)> {
    let Some(Bytes) = crate::assetBytes(Path) else { return Vec::new() };
    parseObjParts(&String::from_utf8_lossy(&Bytes), Options)
        .into_iter()
        .filter_map(|(Name, Triangles)| {
            let Key = format!("{Path}#{Name}");
            let Mesh = cached(&Key).or_else(|| build(&Key, &Triangles, Material))?;
            Some((Name, Mesh))
        })
        .collect()
}

pub fn get(Name: &str) -> Option<Object> {
    cached(Name)
}
