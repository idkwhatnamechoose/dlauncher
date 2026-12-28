use iced::widget::{button, column, row, text, Center, Column};
use iced::{Alignment, Element, Length, Sandbox, Settings, Theme};

struct DLAuncher {
    counter: i32,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Increment,
}

impl Sandbox for DLAuncher {
    type Message = Message;

    fn title(&self) -> String {
        "DLauncher".to_string()
    }

    fn view(&self) -> Element<Message> {
        let heading = text("DLauncher").size(24).style(iced::theme::Text::Heading);

        let content = column![
            heading,
            text("If you see this, iced works!").size(16),
            row![
                button(text("Increment")).on_press(Message::Increment),
                text(format!("Counter: {}", self.counter)).size(14)
            ]
            .spacing(20)
        ]
        .spacing(20)
        .padding(20);

        column![content].align_x(Alignment::Center).into()
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Increment => self.counter += 1,
        }
    }
}

fn main() -> iced::Result {
    DLAuncher::run(Settings {
        theme: Theme::Light,
        ..Settings::default()
    })
}
