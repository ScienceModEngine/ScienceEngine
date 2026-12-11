use serde_json::Value;

use crate::bundle::Entry;

pub const Magic: &[u8; 8] = b"SCISKIN1";

struct Bone {
    Name: String,
    Parent: i32,
    Translation: [f32; 3],
    Rotation: [f32; 4],
    Scale: [f32; 3],
    InverseBind: [f32; 16],
}

struct Channel {
    Bone: u32,
    Path: u8,
    Step: bool,
    Times: Vec<f32>,
    Values: Vec<f32>,
}

struct Clip {
    Name: String,
    Duration: f32,
    Channels: Vec<Channel>,
}

struct Vertex {
    Position: [f32; 3],
    Normal: [f32; 3],
    Uv: [f32; 2],
    Joints: [u16; 4],
    Weights: [f32; 4],
}

fn decodeBase64(Text: &str) -> Result<Vec<u8>, String> {
    let mut Out = Vec::with_capacity(Text.len() * 3 / 4);
    let mut Buffer = 0u32;
    let mut Bits = 0;
    for Byte in Text.bytes() {
        let Value = match Byte {
            b'A'..=b'Z' => Byte - b'A',
            b'a'..=b'z' => Byte - b'a' + 26,
            b'0'..=b'9' => Byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err(format!("bad base64 character {}", Byte as char)),
        } as u32;
        Buffer = (Buffer << 6) | Value;
        Bits += 6;
        if Bits >= 8 {
            Bits -= 8;
            Out.push((Buffer >> Bits) as u8);
            Buffer &= (1 << Bits) - 1;
        }
    }
    Ok(Out)
}

fn folderOf(Path: &str) -> &str {
    Path.rfind('/').map(|At| &Path[..At + 1]).unwrap_or("")
}

struct Document {
    Json: Value,
    Buffers: Vec<Vec<u8>>,
}

fn open(Path: &str, Bytes: &[u8], Others: &[Entry]) -> Result<Document, String> {
    let (Json, Binary): (Value, Option<Vec<u8>>) = if Bytes.starts_with(b"glTF") {
        let mut At = 12;
        let mut Json = None;
        let mut Binary = None;
        while At + 8 <= Bytes.len() {
            let Length = u32::from_le_bytes(Bytes[At..At + 4].try_into().unwrap()) as usize;
            let Kind = &Bytes[At + 4..At + 8];
            let Body = Bytes.get(At + 8..At + 8 + Length).ok_or("a GLB chunk runs past the end of the file")?;
            if Kind == b"JSON" {
                Json = Some(serde_json::from_slice(Body).map_err(|Problem| format!("GLB JSON: {Problem}"))?);
            } else if Kind == b"BIN\0" {
                Binary = Some(Body.to_vec());
            }
            At += 8 + Length;
        }
        (Json.ok_or("the GLB file has no JSON chunk")?, Binary)
    } else {
        (serde_json::from_slice(Bytes).map_err(|Problem| format!("glTF JSON: {Problem}"))?, None)
    };
    let mut Buffers = Vec::new();
    for (Index, Buffer) in Json["buffers"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let Data = match Buffer["uri"].as_str() {
            Some(Uri) if Uri.starts_with("data:") => decodeBase64(Uri.split_once(',').map(|(_, Rest)| Rest).unwrap_or(""))?,
            Some(Uri) => {
                let Wanted = format!("{}{}", folderOf(Path), Uri);
                Others.iter().find(|Item| Item.Path == Wanted).map(|Item| Item.Bytes.clone()).ok_or(format!("buffer file {Wanted} is not in the assets folder"))?
            }
            None if Index == 0 => Binary.clone().ok_or("buffer 0 has no data")?,
            None => return Err(format!("buffer {Index} has no data")),
        };
        Buffers.push(Data);
    }
    Ok(Document { Json, Buffers })
}

impl Document {
    fn accessor(&self, Index: usize) -> Result<Vec<Vec<f32>>, String> {
        let Accessor = &self.Json["accessors"][Index];
        let Count = Accessor["count"].as_u64().ok_or("accessor without count")? as usize;
        let Width = match Accessor["type"].as_str().unwrap_or("") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            Other => return Err(format!("accessor type {Other} is not supported")),
        };
        let Component = Accessor["componentType"].as_u64().unwrap_or(0);
        let Size = match Component {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            Other => return Err(format!("component type {Other} is not supported")),
        };
        let Normalized = Accessor["normalized"].as_bool().unwrap_or(false);
        let Some(ViewIndex) = Accessor["bufferView"].as_u64() else { return Ok(vec![vec![0.0; Width]; Count]) };
        let View = &self.Json["bufferViews"][ViewIndex as usize];
        let Buffer = self.Buffers.get(View["buffer"].as_u64().unwrap_or(0) as usize).ok_or("missing buffer")?;
        let Start = View["byteOffset"].as_u64().unwrap_or(0) as usize + Accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        let Stride = View["byteStride"].as_u64().map(|Value| Value as usize).unwrap_or(Width * Size);
        let mut Out = Vec::with_capacity(Count);
        for Item in 0..Count {
            let mut Row = Vec::with_capacity(Width);
            for Part in 0..Width {
                let At = Start + Item * Stride + Part * Size;
                let Raw = Buffer.get(At..At + Size).ok_or("an accessor reads past its buffer")?;
                let Value = match Component {
                    5120 => {
                        let Found = Raw[0] as i8 as f32;
                        if Normalized { (Found / 127.0).max(-1.0) } else { Found }
                    }
                    5121 => {
                        let Found = Raw[0] as f32;
                        if Normalized { Found / 255.0 } else { Found }
                    }
                    5122 => {
                        let Found = i16::from_le_bytes([Raw[0], Raw[1]]) as f32;
                        if Normalized { (Found / 32767.0).max(-1.0) } else { Found }
                    }
                    5123 => {
                        let Found = u16::from_le_bytes([Raw[0], Raw[1]]) as f32;
                        if Normalized { Found / 65535.0 } else { Found }
                    }
                    5125 => u32::from_le_bytes([Raw[0], Raw[1], Raw[2], Raw[3]]) as f32,
                    _ => f32::from_le_bytes([Raw[0], Raw[1], Raw[2], Raw[3]]),
                };
                Row.push(Value);
            }
            Out.push(Row);
        }
        Ok(Out)
    }

    fn indices(&self, Index: usize) -> Result<Vec<u32>, String> {
        let Accessor = &self.Json["accessors"][Index];
        let Count = Accessor["count"].as_u64().unwrap_or(0) as usize;
        let Component = Accessor["componentType"].as_u64().unwrap_or(0);
        let Size = match Component {
            5121 => 1,
            5123 => 2,
            5125 => 4,
            Other => return Err(format!("index type {Other} is not supported")),
        };
        let View = &self.Json["bufferViews"][Accessor["bufferView"].as_u64().ok_or("indices without a buffer view")? as usize];
        let Buffer = self.Buffers.get(View["buffer"].as_u64().unwrap_or(0) as usize).ok_or("missing buffer")?;
        let Start = View["byteOffset"].as_u64().unwrap_or(0) as usize + Accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        (0..Count)
            .map(|Item| {
                let At = Start + Item * Size;
                let Raw = Buffer.get(At..At + Size).ok_or("indices read past their buffer")?;
                Ok(match Size {
                    1 => Raw[0] as u32,
                    2 => u16::from_le_bytes([Raw[0], Raw[1]]) as u32,
                    _ => u32::from_le_bytes([Raw[0], Raw[1], Raw[2], Raw[3]]),
                })
            })
            .collect()
    }
}

fn nodeTrs(Node: &Value) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let read = |Field: &str, Default: &[f32]| -> Vec<f32> { Node[Field].as_array().map(|List| List.iter().map(|Item| Item.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_else(|| Default.to_vec()) };
    if let Some(Matrix) = Node["matrix"].as_array() {
        let M: Vec<f32> = Matrix.iter().map(|Item| Item.as_f64().unwrap_or(0.0) as f32).collect();
        if M.len() == 16 {
            let Scale = [(M[0] * M[0] + M[1] * M[1] + M[2] * M[2]).sqrt(), (M[4] * M[4] + M[5] * M[5] + M[6] * M[6]).sqrt(), (M[8] * M[8] + M[9] * M[9] + M[10] * M[10]).sqrt()];
            let R = |Row: usize, Column: usize| M[Column * 4 + Row] / Scale[Column].max(1e-8);
            let Trace = R(0, 0) + R(1, 1) + R(2, 2);
            let Rotation = if Trace > 0.0 {
                let S = (Trace + 1.0).sqrt() * 2.0;
                [(R(2, 1) - R(1, 2)) / S, (R(0, 2) - R(2, 0)) / S, (R(1, 0) - R(0, 1)) / S, 0.25 * S]
            } else if R(0, 0) > R(1, 1) && R(0, 0) > R(2, 2) {
                let S = (1.0 + R(0, 0) - R(1, 1) - R(2, 2)).sqrt() * 2.0;
                [0.25 * S, (R(0, 1) + R(1, 0)) / S, (R(0, 2) + R(2, 0)) / S, (R(2, 1) - R(1, 2)) / S]
            } else if R(1, 1) > R(2, 2) {
                let S = (1.0 + R(1, 1) - R(0, 0) - R(2, 2)).sqrt() * 2.0;
                [(R(0, 1) + R(1, 0)) / S, 0.25 * S, (R(1, 2) + R(2, 1)) / S, (R(0, 2) - R(2, 0)) / S]
            } else {
                let S = (1.0 + R(2, 2) - R(0, 0) - R(1, 1)).sqrt() * 2.0;
                [(R(0, 2) + R(2, 0)) / S, (R(1, 2) + R(2, 1)) / S, 0.25 * S, (R(1, 0) - R(0, 1)) / S]
            };
            return ([M[12], M[13], M[14]], Rotation, Scale);
        }
    }
    let T = read("translation", &[0.0, 0.0, 0.0]);
    let R = read("rotation", &[0.0, 0.0, 0.0, 1.0]);
    let S = read("scale", &[1.0, 1.0, 1.0]);
    ([T[0], T[1], T[2]], [R[0], R[1], R[2], R[3]], [S[0], S[1], S[2]])
}

pub fn compile(Path: &str, Bytes: &[u8], Others: &[Entry]) -> Result<Vec<u8>, String> {
    let Doc = open(Path, Bytes, Others).map_err(|Problem| format!("{Path}: {Problem}"))?;
    let fail = |Problem: String| format!("{Path}: {Problem}");
    let Nodes = Doc.Json["nodes"].as_array().cloned().unwrap_or_default();
    let MeshNode = Nodes.iter().position(|Node| Node.get("mesh").is_some() && Node.get("skin").is_some()).ok_or_else(|| fail("no node has both a mesh and a skin (export with the armature and its weights)".into()))?;
    let Skin = &Doc.Json["skins"][Nodes[MeshNode]["skin"].as_u64().unwrap_or(0) as usize];
    let Joints: Vec<usize> = Skin["joints"].as_array().ok_or_else(|| fail("the skin has no joints".into()))?.iter().filter_map(|Item| Item.as_u64().map(|Value| Value as usize)).collect();
    let InverseBinds = match Skin["inverseBindMatrices"].as_u64() {
        Some(Index) => Doc.accessor(Index as usize).map_err(fail)?,
        None => vec![vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]; Joints.len()],
    };
    let mut Parents = vec![-1i32; Nodes.len()];
    for (Index, Node) in Nodes.iter().enumerate() {
        for Child in Node["children"].as_array().cloned().unwrap_or_default() {
            if let Some(Child) = Child.as_u64() {
                Parents[Child as usize] = Index as i32;
            }
        }
    }
    let mut Order: Vec<usize> = Vec::new();
    for Joint in &Joints {
        let mut Chain = vec![*Joint];
        let mut At = Parents[*Joint];
        while At >= 0 && At as usize != MeshNode {
            Chain.push(At as usize);
            At = Parents[At as usize];
        }
        for Node in Chain.into_iter().rev() {
            if !Order.contains(&Node) {
                Order.push(Node);
            }
        }
    }
    let Bones: Vec<Bone> = Order
        .iter()
        .map(|Node| {
            let (Translation, Rotation, Scale) = nodeTrs(&Nodes[*Node]);
            let Parent = Order.iter().position(|Found| *Found as i32 == Parents[*Node]).map(|At| At as i32).unwrap_or(-1);
            let InverseBind = Joints.iter().position(|Joint| Joint == Node).and_then(|At| InverseBinds.get(At)).map(|Matrix| {
                let mut Out = [0.0f32; 16];
                Out.copy_from_slice(&Matrix[..16]);
                Out
            });
            Bone {
                Name: Nodes[*Node]["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("bone{Node}")),
                Parent,
                Translation,
                Rotation,
                Scale,
                InverseBind: InverseBind.unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            }
        })
        .collect();
    let JointBone: Vec<u16> = Joints.iter().map(|Joint| Order.iter().position(|Found| Found == Joint).unwrap_or(0) as u16).collect();
    let Mesh = &Doc.Json["meshes"][Nodes[MeshNode]["mesh"].as_u64().unwrap_or(0) as usize];
    let mut Vertices: Vec<Vertex> = Vec::new();
    let mut Indices: Vec<u32> = Vec::new();
    for Primitive in Mesh["primitives"].as_array().cloned().unwrap_or_default() {
        if Primitive["mode"].as_u64().unwrap_or(4) != 4 {
            continue;
        }
        let Attributes = &Primitive["attributes"];
        let read = |Name: &str| -> Result<Option<Vec<Vec<f32>>>, String> { Attributes[Name].as_u64().map(|Index| Doc.accessor(Index as usize)).transpose() };
        let Positions = read("POSITION").map_err(fail)?.ok_or_else(|| fail("a primitive has no positions".into()))?;
        let Normals = read("NORMAL").map_err(fail)?;
        let Uvs = read("TEXCOORD_0").map_err(fail)?;
        let JointList = read("JOINTS_0").map_err(fail)?.ok_or_else(|| fail("a primitive has no joint indices (JOINTS_0)".into()))?;
        let WeightList = read("WEIGHTS_0").map_err(fail)?.ok_or_else(|| fail("a primitive has no weights (WEIGHTS_0)".into()))?;
        let Base = Vertices.len() as u32;
        for Index in 0..Positions.len() {
            let P = &Positions[Index];
            let N = Normals.as_ref().and_then(|List| List.get(Index)).cloned().unwrap_or(vec![0.0, 0.0, 0.0]);
            let U = Uvs.as_ref().and_then(|List| List.get(Index)).cloned().unwrap_or(vec![0.0, 0.0]);
            let J = &JointList[Index];
            let W = &WeightList[Index];
            let Total: f32 = W.iter().take(4).sum::<f32>().max(1e-6);
            Vertices.push(Vertex {
                Position: [P[0], P[1], P[2]],
                Normal: [N[0], N[1], N[2]],
                Uv: [U[0], U[1]],
                Joints: [0, 1, 2, 3].map(|Slot| JointBone.get(J[Slot] as usize).copied().unwrap_or(0)),
                Weights: [0, 1, 2, 3].map(|Slot| W[Slot] / Total),
            });
        }
        match Primitive["indices"].as_u64() {
            Some(Index) => Indices.extend(Doc.indices(Index as usize).map_err(fail)?.into_iter().map(|Found| Found + Base)),
            None => Indices.extend((0..Positions.len() as u32).map(|Found| Found + Base)),
        }
    }
    if Vertices.is_empty() {
        return Err(fail("the skinned mesh has no triangles".into()));
    }
    let mut Clips = Vec::new();
    for (Number, Animation) in Doc.Json["animations"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let Samplers = Animation["samplers"].as_array().cloned().unwrap_or_default();
        let mut Channels = Vec::new();
        let mut Duration = 0.0f32;
        for Channel_ in Animation["channels"].as_array().cloned().unwrap_or_default() {
            let Target = &Channel_["target"];
            let Some(Node) = Target["node"].as_u64() else { continue };
            let Some(Bone) = Order.iter().position(|Found| *Found == Node as usize) else { continue };
            let Path = match Target["path"].as_str().unwrap_or("") {
                "translation" => 0u8,
                "rotation" => 1,
                "scale" => 2,
                _ => continue,
            };
            let Sampler = &Samplers[Channel_["sampler"].as_u64().unwrap_or(0) as usize];
            let Times: Vec<f32> = Doc.accessor(Sampler["input"].as_u64().unwrap_or(0) as usize).map_err(fail)?.into_iter().map(|Row| Row[0]).collect();
            let Output = Doc.accessor(Sampler["output"].as_u64().unwrap_or(0) as usize).map_err(fail)?;
            let Interpolation = Sampler["interpolation"].as_str().unwrap_or("LINEAR");
            let Values: Vec<f32> = if Interpolation == "CUBICSPLINE" { Output.chunks(3).flat_map(|Triple| Triple.get(1).cloned().unwrap_or_default()).collect() } else { Output.into_iter().flatten().collect() };
            Duration = Duration.max(Times.last().copied().unwrap_or(0.0));
            Channels.push(Channel { Bone: Bone as u32, Path, Step: Interpolation == "STEP", Times, Values });
        }
        Clips.push(Clip { Name: Animation["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("clip{Number}")), Duration, Channels });
    }
    let mut Out: Vec<u8> = Vec::new();
    Out.extend_from_slice(Magic);
    for Count in [Vertices.len(), Indices.len(), Bones.len(), Clips.len()] {
        Out.extend_from_slice(&(Count as u32).to_le_bytes());
    }
    let floats = |Out: &mut Vec<u8>, Values: &[f32]| {
        for Value in Values {
            Out.extend_from_slice(&Value.to_le_bytes());
        }
    };
    let name = |Out: &mut Vec<u8>, Text: &str| {
        Out.extend_from_slice(&(Text.len() as u16).to_le_bytes());
        Out.extend_from_slice(Text.as_bytes());
    };
    for Found in &Vertices {
        floats(&mut Out, &Found.Position);
        floats(&mut Out, &Found.Normal);
        floats(&mut Out, &Found.Uv);
        for Joint in Found.Joints {
            Out.extend_from_slice(&Joint.to_le_bytes());
        }
        floats(&mut Out, &Found.Weights);
    }
    for Index in &Indices {
        Out.extend_from_slice(&Index.to_le_bytes());
    }
    for Found in &Bones {
        name(&mut Out, &Found.Name);
        Out.extend_from_slice(&Found.Parent.to_le_bytes());
        floats(&mut Out, &Found.Translation);
        floats(&mut Out, &Found.Rotation);
        floats(&mut Out, &Found.Scale);
        floats(&mut Out, &Found.InverseBind);
    }
    for Found in &Clips {
        name(&mut Out, &Found.Name);
        floats(&mut Out, &[Found.Duration]);
        Out.extend_from_slice(&(Found.Channels.len() as u32).to_le_bytes());
        for Item in &Found.Channels {
            Out.extend_from_slice(&Item.Bone.to_le_bytes());
            Out.push(Item.Path);
            Out.push(Item.Step as u8);
            Out.extend_from_slice(&(Item.Times.len() as u32).to_le_bytes());
            floats(&mut Out, &Item.Times);
            floats(&mut Out, &Item.Values);
        }
    }
    Ok(Out)
}
