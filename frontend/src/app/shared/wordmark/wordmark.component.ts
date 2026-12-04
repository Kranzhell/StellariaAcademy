import { Component, Input } from '@angular/core';


@Component({
  selector: 'stl-wordmark',
  imports: [],
  templateUrl: './wordmark.component.html',
  styleUrl: './wordmark.component.scss',
})
export class WordmarkComponent {
  @Input() size: 'sm' | 'lg' = 'sm';
  @Input() compact = false;
}