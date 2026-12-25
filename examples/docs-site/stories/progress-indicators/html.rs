use surface_material_html::{progress_indicator, Node, Plain, ProgressIndicatorOptions};

pub fn upload_progress() -> Node<Plain> {
    let options = ProgressIndicatorOptions::new("upload", "Uploading photos");
    //@ options
    progress_indicator::<Plain>(options).expect("valid progress indicator")
}
