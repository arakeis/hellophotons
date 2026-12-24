"""Trois choix visibles, enregistrés pour la prochaine ouverture."""

from PySide6.QtCore import Qt
from PySide6.QtWidgets import QButtonGroup, QDialog, QLabel, QPushButton, QRadioButton, QVBoxLayout

from branding import NAME
from qt_language import display_locale, language_preference, save_language, system_language, t
from dust_messages import resolve_language


class LanguageDialog(QDialog):
    def __init__(self, parent, settings):
        super().__init__(parent)
        self.setWindowTitle(t("dust.settings.language"))
        self.settings = settings
        self.saved = language_preference(settings)
        self.session_language = resolve_language(None, display_locale().name())
        self.system_language = system_language()
        layout = QVBoxLayout(self)
        self.choices = QButtonGroup(self)
        self.options = {}
        self.notice = QLabel()
        self.notice.setTextFormat(Qt.PlainText)
        self.notice.setWordWrap(True)
        self.notice.setMinimumWidth(300)

        self.hint = QLabel(t("settings.language.systemHint"))
        self.hint.setWordWrap(True)
        self.hint.setVisible(self.saved is None)
        for choice, name in (
            (None, t("settings.language.system")),
            ("fr", "Français"),
            ("en", "English"),
        ):
            option = QRadioButton(name)
            self.choices.addButton(option)
            self.options[choice] = option
            option.setChecked(choice == self.saved)
            option.clicked.connect(lambda _checked, value=choice: self.select(value))
            layout.addWidget(option)
            if choice is None:
                layout.addWidget(self.hint)
        layout.addWidget(self.notice)
        self.notice.hide()
        close = QPushButton(t("common.close"))
        close.clicked.connect(self.accept)
        layout.addWidget(close, alignment=Qt.AlignRight)

    def select(self, choice):
        if choice == self.saved or save_language(self.settings, choice):
            self.saved = choice
            changed = resolve_language(choice, self.system_language) != self.session_language
            self.notice.setText(t("settings.language.nextLaunch", app=NAME) if changed else "")
            self.notice.setVisible(changed)
        else:
            previous = self.options[self.saved]
            previous.setChecked(True)
            previous.setFocus()
            self.notice.setText(t("settings.language.saveError"))
            self.notice.show()
        self.hint.setVisible(self.saved is None)
