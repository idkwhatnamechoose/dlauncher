use slint::{ComponentHandle, SharedString, Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AppData {
    counter: i32,
}

slint! {
    export component MainWindow {
        in property <int> counter;
        
        VerticalLayout {
            Text {
                text: "🎮 DLAuncher";
                font-size: 24px;
            }
            
            Text {
                text: "Тест Slint 1.0";
                font-size: 16px;
            }
            
            Button {
                text: "Инкрементировать";
                clicked => {
                    counter += 1;
                }
            }
            
            Text {
                text: counter;
            }
        }
    }
}

fn main() {
    let window = MainWindow::new();
    window.set_counter(0);
    window.show();
    slint::run_event_loop();
}
