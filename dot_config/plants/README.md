leafs!

This is a small program which generates an ASCII/Unicode/Nerd Font-based landscape. The trees are based on [Blake's Jupyter notebook](https://github.com/bmitc/fsharp-science-and-math-notebooks/blob/main/the-algorithmic-beauty-of-plants.ipynb). When I saw that, I was reminded of the [cbonsai](https://gitlab.com/jallbrit/cbonsai) tool, which I once used as a startup page for my shell. I don't remember why I stopped using it? Anyway, my shell has been taking a few hundred milliseconds to start up due to some plugins for detecting Git status and such, so I thought it would be nice to have an immediately available _something_ on screen.

The program uses alternate screen mode to display the animation while shell initialization can continue in the background. I don't want to need to think about another thing when I use my shell, so this exits when you press any character and passes the keypress(es) which were captured through to the underlying shell... unless they're escape, space, or enter, which aren't passed through.

run `cargo run` to generate and print a single frame, and `cargo run -- --splash` to run it forever until a keypress is received.

https://github.com/user-attachments/assets/b5761a14-366c-42e1-b49b-955afbd5e2f5
