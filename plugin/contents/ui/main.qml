import QtQuick
import org.kde.plasma.plasmoid
import "dados.js" as Dados

WallpaperItem {
    id: root
    Rectangle {
        id: raiz
        anchors.fill: parent
        color: "black"

        // ---- Ajustes: vêm da janela de configurações ----
        property int duracaoRevelacao: root.configuration.duracaoRevelacao
        property real vida: Dados.duracoes.length > 1 ? 0 : root.configuration.vida
        property real forcaOnda: root.configuration.forcaOnda
        property real chanceGlitch: root.configuration.chanceGlitch
        property bool crt: root.configuration.crt && Dados.duracoes.length <= 1
        property int intervalo: 50           // ms entre quadros da tela (50 = 20 fps)

        property real progresso: 0
        property real tempo: 0
        property real glitchY: 0
        property int glitch: 0
        property int quadro: 0

        // Pausa quando há uma janela em tela cheia. É criado em separado e protegido:
        // se o módulo do Plasma não existir, o plugin segue funcionando sem pausa.
        property var monitor: null
        readonly property bool pausado: monitor !== null && monitor.cheia
        Component.onCompleted: {
            try {
                monitor = Qt.createQmlObject(`
                    import QtQuick
                    import org.kde.taskmanager as TaskManager
                    Item {
                        property bool cheia: false
                        function verificar() {
                            for (var i = 0; i < tarefas.count; i++) {
                                if (tarefas.data(tarefas.index(i, 0), TaskManager.AbstractTasksModel.IsFullScreen)) {
                                    cheia = true
                                    return
                                }
                            }
                            cheia = false
                        }
                        TaskManager.VirtualDesktopInfo { id: desktops }
                        TaskManager.ActivityInfo { id: atividades }
                        TaskManager.TasksModel {
                            id: tarefas
                            virtualDesktop: desktops.currentDesktop
                            activity: atividades.currentActivity
                            filterByVirtualDesktop: true
                            filterByActivity: true
                            groupMode: TaskManager.TasksModel.GroupDisabled
                            onDataChanged: Qt.callLater(verificar)
                            onCountChanged: Qt.callLater(verificar)
                        }
                    }`, raiz, "monitorTelaCheia")
            } catch (e) {
                console.log("ASCII Wall: pausa em tela cheia indisponível: " + e)
            }
        }
        property int relogio: 0              // ms no quadro atual do GIF

        Image { id: imgBrilho; source: Qt.resolvedUrl("brilho.png"); visible: false; smooth: false }
        Image { id: imgCor;    source: Qt.resolvedUrl("cor.png");    visible: false; smooth: false }
        Image { id: imgAtlas;  source: Qt.resolvedUrl("atlas.png");  visible: false }

        readonly property real colunas: Dados.colunas
        readonly property real linhas: Dados.linhas
        // cada caractere tem proporção 1:2; a arte cabe inteira na tela
        readonly property real fator: Math.min(width / colunas, height / (linhas * 2))
        readonly property real areaL: colunas * fator
        readonly property real areaA: linhas * 2 * fator

        ShaderEffect {
            anchors.fill: parent
            property variant brilho: imgBrilho
            property variant cor: imgCor
            property variant atlas: imgAtlas
            property vector2d res: Qt.vector2d(width, height)
            property vector4d area: Qt.vector4d((width - raiz.areaL) / 2, (height - raiz.areaA) / 2, raiz.areaL, raiz.areaA)
            property vector2d grade: Qt.vector2d(raiz.colunas, raiz.linhas)
            property vector2d folha: Qt.vector2d(Dados.folhaColunas, Dados.folhaLinhas)
            property real quadro: raiz.quadro
            property real escala: Math.pow(12, 1 - raiz.progresso)
            property real tempo: raiz.tempo
            property real vida: raiz.vida
            property real onda: raiz.forcaOnda
            property real glitchY: raiz.glitchY
            property real glitchOn: raiz.glitch > 0 ? 1 : 0
            property real crt: raiz.crt && raiz.progresso >= 1 ? 1 : 0
            property real nchars: Math.max(1, imgAtlas.implicitWidth / 16)
            fragmentShader: "shader.frag.qsb"
        }

        NumberAnimation on progresso {
            from: 0; to: 1; duration: raiz.duracaoRevelacao
            easing.type: Easing.OutCubic
        }

        Timer {   // só depois que as imagens carregaram
            interval: raiz.intervalo; repeat: true
            running: imgBrilho.status === Image.Ready && imgCor.status === Image.Ready && !raiz.pausado
            onTriggered: {
                raiz.tempo += raiz.intervalo / 1000
                if (Dados.duracoes.length > 1) {   // GIF: avança os quadros
                    raiz.relogio += raiz.intervalo
                    while (raiz.relogio >= Dados.duracoes[raiz.quadro]) {
                        raiz.relogio -= Dados.duracoes[raiz.quadro]
                        raiz.quadro = (raiz.quadro + 1) % Dados.duracoes.length
                    }
                }
                if (raiz.glitch > 0) raiz.glitch--
                else if (raiz.progresso >= 1 && Math.random() < raiz.chanceGlitch) {
                    raiz.glitch = 4
                    raiz.glitchY = Math.random() * raiz.height
                }
            }
        }
    }
}
