use surface_material_html::{switch, Node, Plain, SwitchOptions};

pub fn wifi_switch() -> Node<Plain> {
    let options = SwitchOptions::new("wifi", "wifi", "Wi-Fi");
    //@ options
    switch::<Plain>(options).expect("valid switch")
}
