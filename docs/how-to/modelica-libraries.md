# Use Modelica libraries

A diagram can place the classes of the bundled Fabelica library and of the Modelica Standard Library 4.1.0, the other diagrams of its folder, and the classes of the libraries you add: folders on this computer and libraries from GitHub, for one project or for all of yours. A project is the diagram's folder; its settings are in `fabelica.json` there.

## The libraries of a diagram

**Modelica Libraries…** (++cmd+comma++, in the fabelica menu on macOS, the File menu elsewhere, or **Libraries…** at the foot of the Library panel) lists them in the order they are looked up:

1. **This project**: the libraries listed in the project's `fabelica.json`, for every diagram of the folder;
2. **Every project**: your own list on this computer, then the folder `~/Documents/fabelica/Libraries` (on Windows `Documents\fabelica\Libraries` in your user folder) where it exists;
3. **With fabelica**: the Fabelica library and the Modelica Standard Library.

![The Modelica Libraries dialog: no library of the project yet, none for every project, and what comes with fabelica](../img/modelica-libraries/1-libraries.png)

Each library shows its packages and their versions. The first library in this order that has a package is the one loaded; a package a later library has too is struck through there. Of two versions of a package in one folder, `MyLib 1.0.0` and `MyLib 2.0.0`, the higher is loaded.

## Add a library folder

A library folder holds Modelica packages: each a folder with a `package.mo`, or a single `.mo` file. A folder that is a package itself works too.

1. Open **Modelica Libraries…**.
2. Under **This project** or **Every project**, click **Add a folder…** and choose the folder.

Its packages appear in the Library panel and the Component Library, after the folder's own classes and the Fabelica library, before the MSL. **Remove** takes it off the list; the folder itself stays. A listed folder that is not found (a drive that is away) is left out and said as a warning in the Problems panel. The packages are looked for at the folder's top (and one level below where the top holds no package folder); up to 3000 `.mo` files of a package are read.

## Install a library from GitHub

1. Open **Modelica Libraries…** and click **Add from GitHub…** under **This project** or **Every project**.
2. Type the repository as `owner/repository`, or paste its GitHub address (also the address of a tag's, a branch's or a commit's page), and click **Find its versions**.
3. Choose a version: the repository's tags, its latest release first, and its default branch last. Click **Install**.

![A repository's versions, the newest chosen](../img/modelica-libraries/2-versions.png)

![The library installed: its packages and versions, where it comes from](../img/modelica-libraries/3-installed.png)

At the install fabelica reads the library once as the compiler does, and says what stands in the way of using it, if anything: a file the compiler cannot read, or a library made for another Modelica Standard Library than the 4.1.0 fabelica brings (its `uses` annotation says which; a library for the Standard Library 3 names what 4 has renamed, so its classes do not compile, and a version of it for 4 is what is needed). The library is installed all the same.

fabelica downloads the repository at that version once and keeps its Modelica packages, with its license and readme files, on this computer: every project that lists the library at that version uses the same copy. The project's `fabelica.json` holds the entry as `github:owner/repository@version`, so the project names exactly what it needs.

!!! note "A project from someone else"
    A project that lists a library you have not installed shows it as *not installed on this computer*: click **Install** beside it. Until then the Problems panel says so as a warning, and the library's classes are missing.

**Version…** changes the version of a listed library: the versions are asked of GitHub again, and the chosen one is installed if it is not there yet. Several versions of one library can be installed side by side; each project lists the one it uses. A branch is kept as it was when it was installed: for its newer state, remove the library with its files and install it again. **Remove** takes a library off the list and asks whether its downloaded files go too.

A library is taken from public repositories, without a login. GitHub answers a limited number of such questions an hour from one address; the version can then be typed with the repository (`owner/repository@v1.2.0`). From the command line: `fabelica --lib-install owner/repository@version`.

!!! warning "What the compiler takes"
    fabelica lists and installs any Modelica library. Whether its models run is up to the compiler, rumoca, which does not yet cover everything large libraries use. Run over the examples of the Modelica Standard Library 4.1.0, about seven in ten run; of fifteen well-known libraries from GitHub, few run more than a handful of their examples yet: what stops them are constructs around `outer`, functions reached through a package alias, and other things the compiler is still to learn. A model that does not compile says why in the Log and the Problems panel, and an install says what it found in the way.

## Versions

A Modelica library says its version in its own annotation, `annotation(version = "1.2.0")`, or in its folder's name, `MyLib 1.2.0`. A model says which versions it was made for in its `uses` annotation, which every Modelica tool reads:

```modelica
model Plant
  // …
  annotation(uses(Fabelica(version = "0.2.15"), Modelica(version = "4.1.0"), MyLib(version = "1.2.0")));
end Plant;
```

fabelica leaves this to you: a diagram without `uses` takes the libraries as they are loaded.

- **Record the loaded versions** in **Modelica Libraries…** (under *This diagram's versions*) writes the `uses` annotation for the libraries the diagram names, at the versions loaded now; a library it names that is not loaded (not installed on this computer) keeps the version it has there. **Name no versions** takes it out again.
![The diagram's versions recorded: the Fabelica library's and the MSL's, both as loaded](../img/modelica-libraries/4-uses.png)

- A diagram whose `uses` asks for another version than the one loaded, or for a library that is not there, says so as a warning in the Problems panel and in the dialog. It still runs. To follow it, change the library's version with **Version…**, or record the loaded one.
- A library that says it stands in for older versions without changes (`conversion(noneFromVersion = "1.1.0")`) is taken for them without a warning.
- The Fabelica library's version is fabelica's. A diagram made with an older fabelica opens without a warning; one made with a newer fabelica says so.

## Place the folder's own diagrams

Every diagram (`.mo` file) of the folder is a class the other diagrams there can place: the Library panel and the Component Library list them under **This folder**. A diagram placed in another is drawn by its icon (see [Draw a diagram's icon](draw-an-icon.md)), and connected at its own connectors. Save it, and the windows that place it draw it anew.

A file with a `within` clause belongs to a package: to place its classes, put that package in a library folder. A file of the folder that does not parse stops no other diagram from running.

## Open a class

Right-click a part and choose **Open class**, click **Open class ↗** in its Properties, or ⌘-click a class's name in the **Text** view (or put the cursor on it and press ++f12++). The class opens in a window of its own (one already open comes to the front):

- a diagram of the folder, or a library class that has a file of its own: that file;
- a class that shares its file with others (the Fabelica library's, a package's, most of the MSL's): a copy of its text alone. The window's title says where saving it goes, *— in package.mo*: the class is written back into that file, in its place.

The MSL is read only: its classes' copies say *— the MSL (read only)*, and a change is kept in the copy only. So is a library installed from GitHub (*— an installed library (read only)*): it stays as downloaded, so that a version listed is the same in every project; its circuits too. To change such a library, clone it yourself and add its folder instead.

## Give a library examples

The start page lists a library's examples under its name: its models in a package `Examples` (at any depth) that have an experiment, and its circuits, the `.asc` files in a folder `Examples` (beside the models, `lectures/HSD/EI/PLT/Examples/RC.asc`, or in a folder of circuits alone). A course's exercises can so be a repository on GitHub that the students install: [plt-lecture-fabelica](https://github.com/Fab21-Hochschule-Dusseldorf/plt-lecture-fabelica) is one, its pages built from the same repository.

## Edit the Fabelica library

The Fabelica library as built into fabelica is read only (*— the Fabelica library as built in (read only)*). To change one of its classes:

1. Open the class, change it, and save (++cmd+s++).
2. fabelica asks where the library is to be copied, once:
    - **Into this project**: the project's `Libraries` folder, which becomes its first library folder: for this project only;
    - **Into my libraries**: `~/Documents/fabelica/Libraries`: for every project.
    - **Cancel** saves nothing; the change stays in the window.
3. The copy stands in for the built-in library from then on, and the class is saved into it.

The copy stays as it is when fabelica is updated: what a new version changes in the library reaches the built-in one only.

## Give your classes preview curves

The Component Library shows what a class does by an experiment of its library's: a model `<Library>.Previews.<Class>` (the `Previews` package is not listed as parts). Its annotation says what to draw, each curve as `"label: x, y"` with x and y written as plot expressions:

```modelica
within MyLib.Previews;
model Heater "Outlet temperature after a step of the heating power"
  // … MyLib.Heater h, its sources, connections
  annotation(experiment(StopTime = 60, Interval = 0.1),
    __fabelica(preview(title = "Step response", x = "Time in s", y = "Temperature in K",
      curves = {"T: time, h.T"})));
end Heater;
```

A block of signals alone needs none: fabelica steps its first input and draws its outputs.
