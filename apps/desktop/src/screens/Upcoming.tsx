interface Props {
  title: string;
  text: string;
}

/** Écran prévu par la maquette mais pas encore construit : titre et phrase simple. */
export default function Upcoming({ title, text }: Props) {
  return (
    <section className="screen">
      <header className="screen-header">
        <div className="titles">
          <h1>{title}</h1>
          <span className="lead">{text}</span>
        </div>
      </header>
    </section>
  );
}
