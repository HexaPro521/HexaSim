// Fireworks: rockets that burst into many colours.
gravity(0, -4);
let colors = ["red", "orange", "yellow", "green", "blue", "purple", "pink", "white"];

every(0.8, || {
    let rocket = circle(random(-9, 9), 0.8, 0.12);
    rocket.solid = false;
    rocket.vx = random(-1, 1);
    rocket.vy = random(7, 9.5);
    let color = colors[random(0, 7.99).to_int()];
    rocket.color = color;

    after(random(1.4, 1.9), || {
        for i in 0..24 {
            let spark = circle(rocket.x, rocket.y, 0.1);
            spark.solid = false;
            spark.color = color;
            let a = random(0, 6.28);
            let v = random(1, 4);
            spark.vx = v * cos(a);
            spark.vy = v * sin(a);
            after(random(0.8, 1.8), || remove(spark));
        }
        remove(rocket);
    });
});
