//! Prints the image ID of the guest built on this machine.

fn main() {
    println!("{}", ledger_vm_host::image_id());
}
