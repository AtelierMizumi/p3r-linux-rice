import QtQuick

// The kind of day as the game writes it behind the date: huge condensed letters standing in water. Above the waterline
// they are dim, below it they are lit. Repainted only when the word, its size or a colour changes.
Canvas {
    id: word
    property string text: ""
    property color above: "blue"
    property color below: "cyan"
    property string family: ""
    onTextChanged: requestPaint()
    onAboveChanged: requestPaint()
    onBelowChanged: requestPaint()
    onWidthChanged: requestPaint()
    onPaint: {
        const g = getContext("2d");
        g.reset();
        g.font = "800 100px '" + family + "'";
        const wide = g.measureText(text).width;
        if (!(wide > 0))
            return;
        // Cap height of the face is 0.70 em: the letters are stretched to fill the block exactly, as in the game.
        const draw = colour => {
            g.save();
            g.scale(width / wide, height / 70);
            g.fillStyle = colour;
            g.fillText(text, 0, 70);
            g.restore();
        };
        draw(above);
        g.beginPath();
        g.moveTo(0, height);
        for (let x = 0; x <= width; x += 4)
            g.lineTo(x, height * (0.56 + 0.07 * Math.sin(x / 31) + 0.04 * Math.sin(x / 13 + 1)));
        g.lineTo(width, height);
        g.closePath();
        g.clip();
        draw(below);
    }
}
