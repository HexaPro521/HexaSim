// Knock it down: click to throw a ball at the tower.
let balls = 0;
let blocks = [];

fn is_down(block) { block.y < 0.6 }

// Everything with the name "block" has to fall. Names are under Properties.
for b in bodies() {
    if b.name == "block" { blocks.push(b); }
}

on_click(|x, y| {
    balls += 1;
    let ball = circle(-9, 2.5, 0.35);
    ball.material = "steel";
    ball.color = "gray";
    // Faster when you click farther away.
    ball.vx = (x + 9) * 1.4;
    ball.vy = (y - 2.5) * 1.4 + 3;
});

every(0.2, || {
    let left = 0;
    for b in blocks {
        if exists(b) && !is_down(b) { left += 1; }
    }
    if left == 0 {
        show("Done with " + balls + " balls!");
    } else {
        show("Balls: " + balls + "   Still up: " + left);
    }
});
