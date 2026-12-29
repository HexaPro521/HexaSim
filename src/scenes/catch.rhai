// Catch the balls: move the basket with the left and right arrow keys.
let basket = find("basket");
let score = 0;
let lost = 0;
show("Score: 0");

// A new ball every second, somewhere at the top.
every(1, || {
    let ball = circle(random(-6, 6), 11, 0.3);
    ball.name = "ball";
    ball.material = "rubber";
});

on_step(|| {
    if key("left") && basket.x > -6 { basket.x -= 0.07; }
    if key("right") && basket.x < 6 { basket.x += 0.07; }
});

on_hit(|a, b| {
    // Which of the two is the ball?
    let ball = if a.name == "ball" { a } else { b };
    let other = if a.name == "ball" { b } else { a };
    if ball.name != "ball" { return; }

    if other == basket {
        score += 1;
        remove(ball);
    } else if other.is_ground {
        lost += 1;
        remove(ball);
    }
    show("Score: " + score + "   Lost: " + lost);
});
