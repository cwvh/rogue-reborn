//! The sky: a box model drawn round the eye, behind everything else.

use std::path::Path;
use rogue_reborn::{impact, map, rsb};
use rogue_reborn::util::find_file;
use crate::opengl::*;

struct SkyPart {
    verts: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    texture: u32,
    // A cut-out picture (the moon) rather than a face of the box
    cutout: bool,
}

pub struct SkyDraw {
    parts: Vec<SkyPart>,
}

fn upload(stem: &str, tga: bool, tiled: bool) -> Option<u32> {
    let dir = Path::new("data/texture");
    // Some textures are named with a TGA prefix that the material's file name lacks
    let path = find_file(dir, stem, "rsb").or_else(|| find_file(dir, &format!("TGA{stem}"), "rsb"))?;
    let t = rsb::read(&path).ok()?;
    let mut px = t.to_rgba8();
    if tga && px.chunks_exact(4).all(|p| p[3] == 255) {
        impact::key_alpha(&mut px, t.width as usize, t.height as usize);
    }
    let id = upload_world_rgba_to_gl(t.width, t.height, &px)?;
    unsafe {
        glBindTexture(GL_TEXTURE_2D, id);
        // Clamped, so that the seams between the box's faces do not show. A face that tiles
        // its picture (the stars of a clear night) repeats it.
        let wrap = if tiled { GL_REPEAT } else { GL_CLAMP_TO_EDGE };
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, wrap as i32);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, wrap as i32);
    }
    Some(id)
}

impl SkyDraw {
    pub fn load(name: &str) -> Option<SkyDraw> {
        let model = map::read_model(&Path::new("data/model").join(name)).ok()?;
        let mut parts = Vec::new();
        for object in &model.geometries.objects {
            for od in &object.object_datas {
                let material = model.materials.materials.get(od.material as usize)?;
                let stem = Path::new(&material.filename).file_stem()?.to_string_lossy().to_string();
                let cutout = crate::textures::is_tga(&material.filename);
                let (mut verts, mut uvs) = (Vec::new(), Vec::new());
                let n = od.faces.face_indices.len().min(od.faces.texture_indices.len());
                for k in 0..n {
                    let (i0, i1, i2) = od.faces.face_indices[k];
                    let (t0, t1, t2) = od.faces.texture_indices[k];
                    for (i, t) in [(i0, t0), (i1, t1), (i2, t2)] {
                        let v = &object.vertices[i as usize];
                        verts.push([v.x, v.y, v.z]);
                        let uv = &od.texture_vertices.uv_coords[t as usize];
                        // The faces' v runs from 0 down to -1; clamping needs it in 0..1
                        uvs.push([uv.u, uv.v + 1.0]);
                    }
                }
                let tiled = uvs.iter().any(|uv| uv[0] < 0.0 || uv[0] > 1.0 || uv[1] < 0.0 || uv[1] > 1.0);
                let Some(texture) = upload(&stem, cutout, tiled) else {
                    eprintln!("no texture for the sky's {}", material.filename);
                    continue;
                };
                parts.push(SkyPart { verts, uvs, texture, cutout });
            }
        }
        // The moon sits just inside the box, so it goes on after the faces
        parts.sort_by_key(|p| p.cutout);
        println!("loaded {name} ({} parts)", parts.len());
        Some(SkyDraw { parts })
    }

    pub fn draw(&self, world_view: &[f32; 16]) {
        // The view without its translation, so the sky stays round the eye
        let mut m = *world_view;
        m[12] = 0.0;
        m[13] = 0.0;
        m[14] = 0.0;
        unsafe {
            glPushMatrix();
            glLoadIdentity();
            glMultMatrixf(m.as_ptr());
            glDisable(GL_DEPTH_TEST);
            glDepthMask(0);
            glDisable(GL_CULL_FACE);
            glEnable(GL_TEXTURE_2D);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            for part in &self.parts {
                if part.cutout {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GREATER, 0.02);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                }
                glBindTexture(GL_TEXTURE_2D, part.texture);
                glBegin(GL_TRIANGLES);
                for (v, uv) in part.verts.iter().zip(&part.uvs) {
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
                glEnd();
                if part.cutout {
                    glDisable(GL_ALPHA_TEST);
                    glDisable(GL_BLEND);
                }
            }
            glDepthMask(1);
            glEnable(GL_DEPTH_TEST);
            glPopMatrix();
        }
    }
}
