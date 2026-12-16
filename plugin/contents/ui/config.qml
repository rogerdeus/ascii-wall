import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtQuick.Dialogs
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM
import org.kde.plasma.plasma5support as P5Support

KCM.SimpleKCM {
    id: pagina

    property alias cfg_vida: vida.value
    property alias cfg_forcaOnda: onda.value
    property alias cfg_chanceGlitch: glitch.value
    property alias cfg_crt: crt.checked
    property alias cfg_duracaoRevelacao: revelacao.value
    property real cfg_vidaDefault
    property real cfg_forcaOndaDefault
    property real cfg_chanceGlitchDefault
    property bool cfg_crtDefault
    property int cfg_duracaoRevelacaoDefault

    // pasta onde o plugin está instalado
    readonly property string pasta: Qt.resolvedUrl("../..").toString().replace("file://", "")
    property bool ocupado: false
    property string estado: ""

    function aspas(s) { return "'" + s.replace(/'/g, "'\\''") + "'" }

    P5Support.DataSource {
        id: exec
        engine: "executable"
        connectedSources: []
        onNewData: (fonte, dados) => {
            disconnectSource(fonte)
            pagina.ocupado = false
            const saida = (dados["stdout"] + "\n" + dados["stderr"]).trim()
            pagina.estado = fonte.indexOf("systemctl") >= 0 ? "" : saida
        }
    }

    FileDialog {
        id: dialogo
        title: "Escolher imagem ou GIF"
        nameFilters: ["Imagens (*.png *.jpg *.jpeg *.gif *.webp *.bmp)"]
        onAccepted: {
            const arquivo = decodeURIComponent(selectedFile.toString().replace("file://", ""))
            pagina.ocupado = true
            pagina.estado = "Convertendo..."
            exec.connectSource("python3 " + aspas(pagina.pasta + "contents/code/converter.py") + " "
                + aspas(arquivo) + " -l " + largura.value + (inverter.checked ? " -i" : "")
                + " --saida " + aspas(pagina.pasta + "contents/ui"))
        }
    }

    Kirigami.FormLayout {
        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Imagem" }

        QQC2.SpinBox {
            id: largura
            Kirigami.FormData.label: "Colunas de caracteres:"
            from: 80; to: 400; stepSize: 20; value: 240
        }
        QQC2.CheckBox { id: inverter; text: "Desenho escuro em fundo claro" }
        QQC2.Button {
            text: "Escolher imagem ou GIF..."
            icon.name: "document-open"
            enabled: !pagina.ocupado
            onClicked: dialogo.open()
        }
        QQC2.Label {
            visible: pagina.estado !== ""
            text: pagina.estado
            wrapMode: Text.Wrap
            Layout.maximumWidth: Kirigami.Units.gridUnit * 25
        }
        QQC2.Button {
            text: "Aplicar a nova imagem (reinicia o Plasma)"
            icon.name: "view-refresh"
            enabled: !pagina.ocupado
            onClicked: exec.connectSource("systemctl --user restart plasma-plasmashell")
        }

        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: "Efeitos" }

        RowLayout {
            Kirigami.FormData.label: "Revelação (ms):"
            QQC2.Slider { id: revelacao; from: 500; to: 6000; stepSize: 100 }
            QQC2.Label { text: revelacao.value }
        }
        RowLayout {
            Kirigami.FormData.label: "Troca de caracteres:"
            QQC2.Slider { id: vida; from: 0; to: 20; stepSize: 1 }
            QQC2.Label { text: vida.value === 0 ? "desligada" : vida.value }
        }
        QQC2.CheckBox {
            id: crt
            Kirigami.FormData.label: "TV de tubo (só imagens paradas):"
            text: "Ligada"
        }
        RowLayout {
            Kirigami.FormData.label: "Onda (pixels):"
            enabled: crt.checked
            QQC2.Slider { id: onda; from: 0; to: 30; stepSize: 1 }
            QQC2.Label { text: onda.value }
        }
        RowLayout {
            Kirigami.FormData.label: "Glitch (chance):"
            enabled: crt.checked
            QQC2.Slider { id: glitch; from: 0; to: 0.2; stepSize: 0.01 }
            QQC2.Label { text: glitch.value === 0 ? "desligado" : Math.round(glitch.value * 100) + "%" }
        }
    }
}
