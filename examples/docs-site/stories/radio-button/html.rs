use surface_material_html::{radio_group, Node, Plain, RadioGroupOptions, RadioOption};

pub fn delivery_radios() -> Node<Plain> {
    let standard = RadioOption::new("delivery-standard", "standard", "Standard");
    let express = RadioOption::new("delivery-express", "express", "Express");
    let pickup = RadioOption::new("delivery-pickup", "pickup", "Store pickup");
    let options = RadioGroupOptions::new("delivery", "delivery", "Delivery");
    //@ options
    radio_group::<Plain>(options.options([standard, express, pickup])).expect("valid radio group")
}
