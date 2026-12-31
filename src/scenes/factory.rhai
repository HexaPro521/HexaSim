// A new box every second. The end of the last belt drops them into the container.
let colors = ["orange", "red", "yellow", "green", "blue", "purple"];
let n = 0;
let made = [];

every(1, || {
    let b = box(-7, 9.4, random(0.5, 1), random(0.5, 0.9));
    b.color = colors[n % 6];
    b.material = "rubber";
    n += 1;
    show("Boxes: " + n);
    made.push(b);
    if made.len() > 40 { remove(made.shift()); }
});
